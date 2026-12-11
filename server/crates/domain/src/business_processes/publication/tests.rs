//! Проверки публикации и переключения назначения на PostgreSQL.
#![allow(clippy::unwrap_used, reason = "подготовка данных и проверки DB-тестов")]

use athletica_core::ids::{BusinessProcessNodeId, BusinessProcessRunId};
use athletica_core::permissions::UserPermission;
use athletica_core::testing::TestDb;
use athletica_core::values::NonBlankName;
use serde_json::Value;

use super::super::bindings::lock_for_event;
use super::super::drafts::{Draft, SaveDraft, create_draft, save_draft};
use super::super::nodes::DraftNode;
use super::super::validation::validate_for_execution;
use super::super::{EventType, Position, PublishedDefinition};
use super::*;

/// Момент публикации, переданный вызывающей командой.
fn publication_time() -> Timestamp {
    "2026-10-16T12:00:00Z".parse().unwrap()
}

/// Сотрудник организации с правом управления и записью автора в базе.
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

/// Создаёт редактируемый процесс для истечения абонемента.
async fn draft(db: &TestDb, ctx: &EmployeeCtx, name: &str) -> Draft {
    create_draft(
        ctx,
        &mut db.pool.acquire().await.unwrap(),
        NonBlankName::try_from(name.to_owned()).unwrap(),
        EventType::MembershipExpired,
    )
    .await
    .unwrap()
}

/// Сохраняет завершённый граф и координаты начального и конечного узлов.
async fn complete(db: &TestDb, ctx: &EmployeeCtx, draft: Draft) -> Draft {
    let start = draft.definition.start_node_id.unwrap();
    let end = BusinessProcessNodeId::generate();
    let mut layout = draft.layout;
    layout.positions.insert(end, Position { x: 25.0, y: 42.0 });
    let mut tx = db.pool.begin().await.unwrap();
    let saved = save_draft(
        ctx,
        &mut tx,
        SaveDraft {
            id: draft.id,
            expected_revision: draft.revision,
            name: NonBlankName::try_from(draft.name).unwrap(),
            definition: DraftDefinition {
                nodes: vec![
                    DraftNode::Start {
                        id: start,
                        next: Some(end),
                    },
                    DraftNode::End { id: end },
                ],
                ..draft.definition
            },
            layout,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    saved
}

/// Публикует редакцию и фиксирует ответ либо возвращает ошибку, откатывая транзакцию.
async fn publish_draft(
    db: &TestDb,
    ctx: &EmployeeCtx,
    draft: &Draft,
    binding_revision: i64,
) -> Result<Publication, AppError> {
    let mut tx = db.pool.begin().await?;
    let published = publish(
        ctx,
        &mut tx,
        draft.id,
        draft.revision,
        binding_revision,
        publication_time(),
    )
    .await?;
    tx.commit().await?;
    Ok(published)
}

#[tokio::test]
async fn competing_publications_only_activate_one_version() {
    let db = TestDb::new().await.unwrap();
    let ctx = manager(&db).await;
    let first = complete(&db, &ctx, draft(&db, &ctx, "First").await).await;
    let second = complete(&db, &ctx, draft(&db, &ctx, "Second").await).await;

    let (a, b) = tokio::join!(
        publish_draft(&db, &ctx, &first, 0),
        publish_draft(&db, &ctx, &second, 0)
    );
    let (winner, loser, winning_version, error) = match a {
        Ok(version) => (&first, &second, version, b.unwrap_err()),
        Err(error) => (&second, &first, b.unwrap(), error),
    };
    assert_eq!(error.code(), "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT");
    assert_eq!(winning_version.version_number, 1);
    assert_eq!(winning_version.binding_revision, 1);
    assert_eq!(winning_version.draft_revision, winner.revision + 1);

    let stale = publish_draft(&db, &ctx, loser, 0).await.unwrap_err();
    assert_eq!(stale.code(), "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT");

    let mut tx = db.pool.begin().await.unwrap();
    let assigned = lock_for_event(&mut tx, ctx.org_id, EventType::MembershipExpired)
        .await
        .unwrap();
    assert_eq!(assigned, Some(winning_version.version_id));
    tx.commit().await.unwrap();
    let versions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM business_process_versions")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(versions, 1);

    let replacement = publish_draft(&db, &ctx, loser, 1).await.unwrap();
    assert_eq!(replacement.binding_revision, 2);
    let mut tx = db.pool.begin().await.unwrap();
    assert_eq!(
        disable(&ctx, &mut tx, winner.id, 1)
            .await
            .unwrap_err()
            .code(),
        "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT"
    );
    tx.rollback().await.unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    assert_eq!(
        disable(&ctx, &mut tx, winner.id, 2)
            .await
            .unwrap_err()
            .code(),
        "BUSINESS_PROCESS_NOT_ACTIVE"
    );
    tx.rollback().await.unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    assert_eq!(
        lock_for_event(&mut tx, ctx.org_id, EventType::MembershipExpired)
            .await
            .unwrap(),
        Some(replacement.version_id)
    );
}

#[tokio::test]
async fn publication_snapshots_graph_and_disable_keeps_pinned_run() {
    let db = TestDb::new().await.unwrap();
    let ctx = manager(&db).await;
    let draft = complete(&db, &ctx, draft(&db, &ctx, "Expiry").await).await;
    let first = publish_draft(&db, &ctx, &draft, 0).await.unwrap();
    let start = draft.definition.start_node_id.unwrap();
    let expected_graph = validate_for_execution(&draft.definition, ctx.lang).unwrap();
    let (stored_start, Json(graph), Json(layout), author, published_at): (
        BusinessProcessNodeId,
        Json<PublishedDefinition>,
        Json<Layout>,
        athletica_core::ids::EmployeeId,
        jiff_sqlx::Timestamp,
    ) = sqlx::query_as(
        "SELECT start_node_id, definition, layout, published_by, published_at
         FROM business_process_versions WHERE id = $1",
    )
    .bind(first.version_id)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(stored_start, start);
    assert_eq!(graph, expected_graph);
    assert_eq!(layout, draft.layout);
    assert_eq!(author, ctx.employee.id);
    assert_eq!(published_at.to_jiff(), publication_time());

    let stale = publish_draft(&db, &ctx, &draft, 1).await.unwrap_err();
    assert_eq!(stale.code(), "BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT");
    let mut tx = db.pool.begin().await.unwrap();
    let active = lock_for_event(&mut tx, ctx.org_id, EventType::MembershipExpired)
        .await
        .unwrap()
        .unwrap();
    let run: BusinessProcessRunId = sqlx::query_scalar(
        "WITH event AS (
             INSERT INTO domain_events (id, org_id, event_type, payload)
             VALUES (uuidv7(), $1, 'MembershipExpired', $3) RETURNING id
         )
         INSERT INTO business_process_runs
             (org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
         SELECT v.org_id, event.id, v.process_id, v.id, 'READY', v.start_node_id, $4
         FROM business_process_versions v CROSS JOIN event WHERE v.org_id = $1 AND v.id = $2
         RETURNING business_process_runs.id",
    )
    .bind(ctx.org_id)
    .bind(active)
    .bind(Json(json!({
        "type": "MembershipExpired",
        "membershipId": athletica_core::ids::MembershipId::generate()
    })))
    .bind(publication_time().to_sqlx())
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let draft = complete(
        &db,
        &ctx,
        Draft {
            revision: first.draft_revision,
            ..draft
        },
    )
    .await;
    let second = publish_draft(&db, &ctx, &draft, 1).await.unwrap();
    assert_eq!(second.version_number, 2);

    let mut tx = db.pool.begin().await.unwrap();
    assert_eq!(disable(&ctx, &mut tx, draft.id, 2).await.unwrap(), 3);
    tx.commit().await.unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    assert_eq!(
        lock_for_event(&mut tx, ctx.org_id, EventType::MembershipExpired)
            .await
            .unwrap(),
        None
    );
    tx.commit().await.unwrap();
    let pinned: (
        BusinessProcessVersionId,
        BusinessProcessNodeId,
        String,
        Json<PublishedDefinition>,
    ) = sqlx::query_as(
        "SELECT r.version_id, r.current_node_id, r.state, v.definition
             FROM business_process_runs r JOIN business_process_versions v
               ON v.org_id = r.org_id AND v.id = r.version_id
             WHERE r.id = $1",
    )
    .bind(run)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        pinned,
        (
            first.version_id,
            start,
            "READY".into(),
            Json(expected_graph)
        )
    );

    let audit: Vec<Json<Value>> = sqlx::query_scalar(
        "SELECT data FROM audit_logs WHERE org_id = $1 AND user_id = $2
           AND entity_type = 'business_process' AND entity_id = $3
         ORDER BY (data->>'bindingRevision')::bigint",
    )
    .bind(ctx.org_id)
    .bind(ctx.user_id)
    .bind(draft.id)
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(audit.len(), 3);
    assert_eq!(audit[0].0["activeVersionId"], json!(first.version_id));
    assert_eq!(audit[1].0["previousVersionId"], json!(first.version_id));
    assert_eq!(audit[1].0["activeVersionId"], json!(second.version_id));
    assert_eq!(audit[2].0["previousVersionId"], json!(second.version_id));
    assert!(audit[2].0["activeVersionId"].is_null());
}

#[tokio::test]
async fn publication_rejects_foreign_unauthorized_and_incomplete_drafts() {
    let db = TestDb::new().await.unwrap();
    let mut ctx = manager(&db).await;
    let other = manager(&db).await;
    let draft = draft(&db, &ctx, "Incomplete").await;

    let foreign = publish_draft(&db, &other, &draft, 0).await.unwrap_err();
    assert_eq!(foreign.code(), "BUSINESS_PROCESS_NOT_FOUND");
    let incomplete = publish_draft(&db, &ctx, &draft, 0).await.unwrap_err();
    assert_eq!(incomplete.code(), "BUSINESS_PROCESS_INCOMPLETE");
    assert!(
        incomplete
            .to_string()
            .contains(&messages::field_required(Lang::En, "next"))
    );
    ctx.employee
        .permissions
        .granted
        .remove(&UserPermission::CanManageBusinessProcesses);
    let denied = publish_draft(&db, &ctx, &draft, 0).await.unwrap_err();
    assert_eq!(denied.code(), "PERMISSION_DENIED");

    let mut tx = db.pool.begin().await.unwrap();
    let denied = disable(&ctx, &mut tx, draft.id, 0).await.unwrap_err();
    assert_eq!(denied.code(), "PERMISSION_DENIED");
    tx.rollback().await.unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    let foreign = disable(&other, &mut tx, draft.id, 0).await.unwrap_err();
    assert_eq!(foreign.code(), "BUSINESS_PROCESS_NOT_FOUND");
    tx.rollback().await.unwrap();

    let versions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM business_process_versions")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(versions, 0);
    let bindings: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM business_process_bindings")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(bindings, 0);
}
