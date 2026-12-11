//! Проверки прогнозируемого пути, ошибок примера и отсутствия записей.

use athletica_core::auth::BranchAccess;
use athletica_core::enums::{ContactType, TermPosition};
use athletica_core::permissions::UserPermission;
use i18n::Lang;
use i18n::business_processes::{EMPLOYEE_RECIPIENT_UNAVAILABLE, START_NODE_REQUIRED};
use jiff::civil::date;
use serde_json::Value;

use crate::business_processes::conditions::{
    ComparisonField, ComparisonOperator, ComparisonValue, Condition, DraftComparison,
    MembershipState,
};
use crate::business_processes::nodes::{
    DraftNode, EmailRecipient, NotificationRecipient, TaskAssignee, TextField, TextFragment,
};
use crate::business_processes::{EventType, SchemaVersion};
use crate::testing::{Issue, MembershipFixture, MessagingFixture};

use super::*;

fn draft(nodes: Vec<DraftNode>) -> DraftDefinition {
    DraftDefinition {
        schema_version: SchemaVersion::V1,
        event_type: EventType::MembershipExpired,
        start_node_id: nodes.first().map(DraftNode::id),
        nodes,
    }
}

fn literal(text: &str) -> Vec<TextFragment> {
    vec![TextFragment::Text { text: text.into() }]
}

fn gateway(
    id: BusinessProcessNodeId,
    field: ComparisonField,
    value: ComparisonValue,
    on_true: BusinessProcessNodeId,
    on_false: BusinessProcessNodeId,
) -> DraftNode {
    DraftNode::Condition {
        id,
        condition: Some(Condition::Compare {
            comparison: DraftComparison {
                field: Some(field),
                operator: Some(ComparisonOperator::Eq),
                value: Some(value),
            },
        }),
        on_true: Some(on_true),
        on_false: Some(on_false),
    }
}

/// Снимает полные строки таблиц предметных эффектов, истории, аудита и очередей.
async fn stored_effects(conn: &mut PgConnection) -> Result<Vec<Value>, sqlx::Error> {
    let mut snapshot = Vec::new();
    for table in [
        "memberships",
        "membership_events",
        "tasks",
        "notifications",
        "notification_recipients",
        "audit_logs",
        "domain_events",
        "org_emails",
        "business_process_runs",
        "business_process_steps",
        "business_process_step_attempts",
    ] {
        snapshot.push(
            sqlx::query_scalar(&format!(
                "SELECT coalesce(jsonb_agg(data ORDER BY data), '[]'::jsonb)
                 FROM (SELECT to_jsonb(t) AS data FROM {table} t) snapshot"
            ))
            .fetch_one(&mut *conn)
            .await?,
        );
    }
    Ok(snapshot)
}

#[tokio::test]
async fn projected_path_uses_virtual_changes_and_produces_no_writes() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let client = fixture.client().await?;
    MessagingFixture::new(&fixture.db.pool)
        .contact(
            fixture.ctx.org_id,
            client,
            ContactType::Email,
            "client@example.org",
        )
        .await;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let now = MembershipFixture::noon(date(2026, 11, 20))?;
    let [
        start,
        extend,
        term,
        task,
        notify,
        email,
        close,
        state,
        end,
        unvisited,
    ] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    let new_date = || {
        vec![TextFragment::Field {
            field: TextField::MembershipEndDate,
        }]
    };
    let definition = draft(vec![
        DraftNode::Start {
            id: start,
            next: Some(extend),
        },
        DraftNode::MembershipExtend {
            id: extend,
            days: Some(7.try_into()?),
            reason: Some(literal(" продление ")),
            next: Some(term),
        },
        gateway(
            term,
            ComparisonField::TermPosition,
            ComparisonValue::TermPosition(TermPosition::InTerm),
            task,
            unvisited,
        ),
        DraftNode::TaskCreate {
            id: task,
            title: Some(literal("Проверить абонемент")),
            description: Some(new_date()),
            due_in_days: Some(2),
            assignee: Some(TaskAssignee::Issuer),
            next: Some(notify),
        },
        DraftNode::NotificationSend {
            id: notify,
            recipient: Some(NotificationRecipient::Employee {
                employee_id: Some(fixture.ctx.employee.id),
            }),
            title: Some(literal("Абонемент продлён")),
            text: Some(new_date()),
            next: Some(email),
        },
        DraftNode::EmailSend {
            id: email,
            recipient: Some(EmailRecipient::ClientPrimaryEmail),
            subject: Some(literal("Абонемент")),
            text: Some(new_date()),
            next: Some(close),
        },
        DraftNode::MembershipClose {
            id: close,
            next: Some(state),
        },
        gateway(
            state,
            ComparisonField::MembershipState,
            ComparisonValue::MembershipState(MembershipState::Closed),
            end,
            unvisited,
        ),
        DraftNode::End { id: end },
        DraftNode::End { id: unvisited },
    ]);

    let mut conn = fixture.db.pool.acquire().await?;
    let before = stored_effects(&mut conn).await?;
    let mut manager = fixture.ctx.clone();
    manager.employee.is_owner = false;
    manager.employee.available_branches = BranchAccess::Selected(vec![]);
    manager
        .employee
        .permissions
        .granted
        .insert(UserPermission::CanManageBusinessProcesses);
    let mut tx = fixture.db.pool.begin().await?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await?;
    let path = preview(&manager, &mut tx, &definition, membership, now).await?;
    tx.commit().await?;
    assert_eq!(stored_effects(&mut conn).await?, before);

    let new_end = date(2026, 11, 22);
    let date_text = new_end.to_string();
    let issuer = fixture.ctx.employee.id;
    assert_eq!(
        path,
        [
            (start, PreviewOutcome::Start),
            (
                extend,
                PreviewOutcome::MembershipExtend {
                    end_date: new_end,
                    reason: "продление".into()
                }
            ),
            (
                term,
                PreviewOutcome::Condition {
                    matched: true,
                    comparisons: vec![EvaluatedComparison {
                        path: "condition.comparison".into(),
                        actual: Some(ComparisonValue::TermPosition(TermPosition::InTerm)),
                        matched: true,
                    }]
                }
            ),
            (
                task,
                PreviewOutcome::TaskCreate {
                    client_id: client,
                    title: "Проверить абонемент".into(),
                    description: date_text.clone(),
                    due_date: Some(MembershipFixture::noon(new_end)?),
                    assignee_id: Some(issuer),
                }
            ),
            (
                notify,
                PreviewOutcome::NotificationSend {
                    employee_id: issuer,
                    title: "Абонемент продлён".into(),
                    text: date_text.clone(),
                }
            ),
            (
                email,
                PreviewOutcome::EmailSend {
                    to: vec!["client@example.org".into()],
                    subject: "Абонемент".into(),
                    text: date_text,
                }
            ),
            (
                close,
                PreviewOutcome::MembershipClose {
                    closed_on: date(2026, 11, 20)
                }
            ),
            (
                state,
                PreviewOutcome::Condition {
                    matched: true,
                    comparisons: vec![EvaluatedComparison {
                        path: "condition.comparison".into(),
                        actual: Some(ComparisonValue::MembershipState(MembershipState::Closed)),
                        matched: true,
                    }]
                }
            ),
            (end, PreviewOutcome::End),
        ]
        .map(|(node_id, outcome)| PreviewStep { node_id, outcome })
    );
    Ok(())
}

#[tokio::test]
async fn unavailable_recipient_and_invalid_graph_use_request_language() -> anyhow::Result<()> {
    let mut fixture = MembershipFixture::new().await?;
    fixture.ctx.lang = Lang::En;
    let client = fixture.client().await?;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let now = MembershipFixture::noon(date(2026, 11, 20))?;
    let mut conn = fixture.db.pool.acquire().await?;
    sqlx::query("UPDATE memberships SET issued_by = NULL WHERE id = $1")
        .bind(membership)
        .execute(&mut *conn)
        .await?;
    let [start, notify, end] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    let definition = draft(vec![
        DraftNode::Start {
            id: start,
            next: Some(notify),
        },
        DraftNode::NotificationSend {
            id: notify,
            recipient: Some(NotificationRecipient::Issuer),
            title: Some(literal("Title")),
            text: Some(literal("Body")),
            next: Some(end),
        },
        DraftNode::End { id: end },
    ]);
    let before = stored_effects(&mut conn).await?;
    for (definition, code, message) in [
        (
            definition,
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE",
            EMPLOYEE_RECIPIENT_UNAVAILABLE.en,
        ),
        (
            draft(vec![]),
            "BUSINESS_PROCESS_START",
            START_NODE_REQUIRED.en,
        ),
    ] {
        let result = preview(&fixture.ctx, &mut conn, &definition, membership, now).await;
        assert!(
            matches!(result, Err(AppError::Domain { code: actual_code, message: actual_message } | AppError::BusinessProcessValidation { code: actual_code, message: actual_message, .. })
            if actual_code == code && actual_message == message)
        );
    }
    assert_eq!(stored_effects(&mut conn).await?, before);
    Ok(())
}

#[tokio::test]
async fn denies_foreign_example_and_requires_manage_permission() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let client = fixture.client().await?;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let (other, _) = fixture.other_org().await?;
    let mut no_permission = fixture.ctx.clone();
    no_permission.employee.is_owner = false;
    let now = MembershipFixture::noon(date(2026, 11, 20))?;
    let [start, end] = std::array::from_fn(|_| BusinessProcessNodeId::generate());
    let definition = draft(vec![
        DraftNode::Start {
            id: start,
            next: Some(end),
        },
        DraftNode::End { id: end },
    ]);
    let mut conn = fixture.db.pool.acquire().await?;
    let foreign_employee_id = other.employee.id;
    for (ctx, expected) in [
        (other, "MEMBERSHIP_NOT_FOUND"),
        (no_permission, "PERMISSION_DENIED"),
    ] {
        assert_eq!(
            preview(&ctx, &mut conn, &definition, membership, now)
                .await
                .unwrap_err()
                .code(),
            expected,
        );
    }
    let notify = BusinessProcessNodeId::generate();
    let definition = draft(vec![
        DraftNode::Start {
            id: start,
            next: Some(notify),
        },
        DraftNode::NotificationSend {
            id: notify,
            recipient: Some(NotificationRecipient::Employee {
                employee_id: Some(foreign_employee_id),
            }),
            title: Some(literal("Title")),
            text: Some(literal("Body")),
            next: Some(end),
        },
        DraftNode::End { id: end },
    ]);
    assert_eq!(
        preview(&fixture.ctx, &mut conn, &definition, membership, now)
            .await
            .unwrap_err()
            .code(),
        "BUSINESS_PROCESS_DRAFT_EMPLOYEE_NOT_FOUND",
    );
    Ok(())
}
