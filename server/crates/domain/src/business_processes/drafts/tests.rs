//! Проверки команд черновика на PostgreSQL.
#![allow(clippy::unwrap_used, reason = "подготовка данных и проверки DB-тестов")]

use athletica_core::ids::BusinessProcessVersionId;
use athletica_core::testing::TestDb;

use super::super::Position;
use super::super::nodes::TextFragment;
use super::super::validation::validate_for_execution;
use super::*;

/// Создаёт организацию с сотрудником, явно получившим право управления.
async fn manager(db: &TestDb) -> EmployeeCtx {
    let mut ctx = db.ctx().await.unwrap();
    ctx.lang = Lang::En;
    ctx.employee
        .permissions
        .granted
        .insert(UserPermission::CanManageBusinessProcesses);
    db.insert_employee(&ctx).await.unwrap();
    ctx
}

/// Создаёт черновик процесса истечения.
async fn create(ctx: &EmployeeCtx, conn: &mut PgConnection) -> Result<Draft, AppError> {
    create_draft(
        ctx,
        conn,
        NonBlankName::try_from("Expiration".to_owned()).unwrap(),
        EventType::MembershipExpired,
    )
    .await
}

/// Готовит правку исходного черновика с отметкой, по которой можно отличить её от другой.
fn edit(draft: &Draft, name: &str) -> SaveDraft {
    SaveDraft {
        id: draft.id,
        expected_revision: draft.revision,
        name: NonBlankName::try_from(name.to_owned()).unwrap(),
        definition: draft.definition.clone(),
        layout: draft.layout.clone(),
    }
}

/// Читает черновик отдельно от команды, чтобы проверить хранимую редакцию.
async fn stored(db: &TestDb, id: BusinessProcessId) -> Draft {
    sqlx::query_as("SELECT id, name, draft_revision, draft_definition, draft_layout FROM business_processes WHERE id = $1")
        .bind(id).fetch_one(&db.pool).await.unwrap()
}

/// Создаёт второй процесс, сохраняя действующее назначение, и проверяет неполный граф и ревизии.
#[tokio::test]
async fn creates_and_saves_incomplete_draft_without_changing_active_version() {
    let db = TestDb::new().await.unwrap();
    let ctx = manager(&db).await;
    let mut conn = db.pool.acquire().await.unwrap();
    let current = create(&ctx, &mut conn).await.unwrap();
    let start = current.definition.start_node_id.unwrap();
    let end = BusinessProcessNodeId::generate();
    let published = validate_for_execution(
        &DraftDefinition {
            nodes: vec![
                DraftNode::Start {
                    id: start,
                    next: Some(end),
                },
                DraftNode::End { id: end },
            ],
            ..current.definition.clone()
        },
        ctx.lang,
    )
    .unwrap();
    let version = BusinessProcessVersionId::generate();
    sqlx::query(
        "INSERT INTO business_process_versions
            (id, org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
         VALUES ($1, $2, $3, 'MembershipExpired', 1, $4, $5, $6, '2026-10-16 12:00+00')",
    )
    .bind(version)
    .bind(ctx.org_id)
    .bind(current.id)
    .bind(published.start_node_id)
    .bind(Json(&published))
    .bind(Json(&current.layout))
    .execute(&mut *conn).await.unwrap();
    sqlx::query(
        "INSERT INTO business_process_bindings (org_id, event_type, active_version_id, revision)
         VALUES ($1, 'MembershipExpired', $2, 4)",
    )
    .bind(ctx.org_id)
    .bind(version)
    .execute(&mut *conn)
    .await
    .unwrap();

    let draft = create(&ctx, &mut conn).await.unwrap();
    assert_ne!(draft.id, current.id);
    assert_eq!(draft.revision, 0);
    assert_eq!(draft.definition.event_type, EventType::MembershipExpired);
    let start = draft.definition.start_node_id.unwrap();
    assert_eq!(
        draft.definition.nodes,
        [DraftNode::Start {
            id: start,
            next: None
        }]
    );
    assert_eq!(draft.layout, Layout::default());

    let mut updated = edit(&draft, "New revision");
    let task = BusinessProcessNodeId::generate();
    updated.definition.nodes = vec![
        DraftNode::Start {
            id: start,
            next: Some(task),
        },
        DraftNode::TaskCreate {
            id: task,
            title: None,
            description: None,
            due_in_days: None,
            assignee: Some(TaskAssignee::Employee { employee_id: None }),
            next: None,
        },
    ];
    updated
        .layout
        .positions
        .insert(task, Position { x: 45.0, y: 7.5 });
    let expected_definition = updated.definition.clone();
    let expected_layout = updated.layout.clone();

    let mut tx = db.pool.begin().await.unwrap();
    let saved = save_draft(&ctx, &mut tx, updated).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.name, "New revision");
    assert_eq!(saved.definition, expected_definition);
    assert_eq!(saved.layout, expected_layout);

    let mut tx = db.pool.begin().await.unwrap();
    let error = save_draft(&ctx, &mut tx, edit(&draft, "Outdated revision"))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT");
    tx.rollback().await.unwrap();
    assert_eq!(stored(&db, draft.id).await, saved);
    assert_eq!(stored(&db, current.id).await, current);
    let binding: (BusinessProcessVersionId, i64) = sqlx::query_as(
        "SELECT active_version_id, revision FROM business_process_bindings
         WHERE org_id = $1 AND event_type = 'MembershipExpired'",
    )
    .bind(ctx.org_id)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(binding, (version, 4));
}

/// Требует право на обе команды и скрывает черновик другой организации.
#[tokio::test]
async fn rejects_management_without_permission_and_across_organizations() {
    let db = TestDb::new().await.unwrap();
    let ctx = manager(&db).await;
    let other = manager(&db).await;
    let mut revoked = ctx.clone();
    revoked
        .employee
        .permissions
        .revoked
        .insert(UserPermission::CanManageBusinessProcesses);
    let mut conn = db.pool.acquire().await.unwrap();
    assert_eq!(
        create(&revoked, &mut conn).await.unwrap_err().code(),
        "PERMISSION_DENIED"
    );
    let draft = create(&ctx, &mut conn).await.unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    for (actor, code) in [
        (&revoked, "PERMISSION_DENIED"),
        (&other, "BUSINESS_PROCESS_NOT_FOUND"),
    ] {
        let error = save_draft(actor, &mut tx, edit(&draft, "Unauthorised edit"))
            .await
            .unwrap_err();
        assert_eq!(error.code(), code);
    }
    tx.rollback().await.unwrap();
    assert_eq!(stored(&db, draft.id).await, draft);
}

/// Проверяет принадлежность сотрудников и локализованные ошибки на узле и поле.
#[tokio::test]
async fn validates_fixed_references_and_graph_in_request_language() {
    let db = TestDb::new().await.unwrap();
    let ctx = manager(&db).await;
    let other = manager(&db).await;
    let draft = create(&ctx, &mut db.pool.acquire().await.unwrap())
        .await
        .unwrap();
    let node = BusinessProcessNodeId::generate();
    let rejected = Some(other.employee.id);
    let mut tx = db.pool.begin().await.unwrap();
    for (block, field) in [
        (
            DraftNode::TaskCreate {
                id: node,
                title: None,
                description: None,
                due_in_days: None,
                next: None,
                assignee: Some(TaskAssignee::Employee {
                    employee_id: rejected,
                }),
            },
            "assignee.employeeId",
        ),
        (
            DraftNode::NotificationSend {
                id: node,
                title: None,
                text: None,
                next: None,
                recipient: Some(NotificationRecipient::Employee {
                    employee_id: rejected,
                }),
            },
            "recipient.employeeId",
        ),
        (
            DraftNode::EmailSend {
                id: node,
                subject: None,
                text: None,
                next: None,
                recipient: Some(EmailRecipient::Employee {
                    employee_id: rejected,
                }),
            },
            "recipient.employeeId",
        ),
    ] {
        let mut input = edit(&draft, "Foreign employee");
        input.definition.nodes.push(block);
        let error = save_draft(&ctx, &mut tx, input).await.unwrap_err();
        assert_eq!(error.code(), "BUSINESS_PROCESS_DRAFT_EMPLOYEE_NOT_FOUND");
        assert!(
            error
                .to_string()
                .contains(&format!("Node {node}. The employee in the {field} field")),
            "{error}"
        );
    }

    let email = |subject| DraftNode::EmailSend {
        id: node,
        subject,
        text: None,
        next: None,
        recipient: Some(EmailRecipient::Employee {
            employee_id: Some(ctx.employee.id),
        }),
    };
    let mut input = edit(&draft, "Invalid subject");
    input
        .definition
        .nodes
        .push(email(Some(vec![TextFragment::Text {
            text: "bad\0subject".to_owned(),
        }])));
    let error = save_draft(&ctx, &mut tx, input).await.unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_TEXT_INVALID");
    assert!(
        error
            .to_string()
            .contains(&format!("Node {node}. The subject field")),
        "{error}"
    );

    let mut input = edit(&draft, "Own employee");
    input.definition.nodes.push(email(None));
    let saved = save_draft(&ctx, &mut tx, input).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(saved.revision, 1);
    assert!(saved.definition.nodes.contains(&email(None)));
}
