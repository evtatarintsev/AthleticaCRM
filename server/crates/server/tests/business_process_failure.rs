//! Окончательный отказ исполнителя и уведомления через настоящий HTTP-маршрут.

use std::sync::Arc;

use athletica_core::auth::EmployeeCtx;
use athletica_core::ids::{
    BusinessProcessFailureId, BusinessProcessNodeId, BusinessProcessRunId, UserId,
};
use athletica_core::testing::{TestDb, employee_ctx};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use domain::auth::{AuthUser, sessions};
use domain::business_processes::runs::run_one;
use domain::testing::{Issue, MembershipFixture};
use i18n::business_processes::EXECUTION_TECHNICAL_FAILURE;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use server::config::Config;
use server::state::AppState;
use tower::ServiceExt;
use uuid::Uuid;

const NOW: Timestamp = Timestamp::constant(1_790_000_000, 0);

/// Готовый предметный шаг, который откажет при попытке сохранить задачу.
async fn failing_run(fixture: &MembershipFixture) -> anyhow::Result<BusinessProcessRunId> {
    let client = fixture.client().await?;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let start = BusinessProcessNodeId::generate();
    let task = BusinessProcessNodeId::generate();
    let end = BusinessProcessNodeId::generate();
    let definition = json!({
        "schemaVersion": 1, "eventType": "MembershipExpired", "startNodeId": start,
        "nodes": [
            { "type": "start", "id": start, "next": task },
            { "type": "task_create", "id": task, "next": end, "assignee": { "type": "unassigned" },
              "title": [{ "type": "text", "text": "Проверить абонемент" }], "description": [] },
            { "type": "end", "id": end }
        ]
    });
    sqlx::raw_sql(
        "CREATE FUNCTION reject_task_write() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             RAISE EXCEPTION 'smtp_password=private-test-secret; SMTP trace and SQL driver detail'
                 USING ERRCODE = '23514';
         END;
         $$;
         CREATE TRIGGER reject_task_write AFTER INSERT ON tasks
         FOR EACH ROW EXECUTE FUNCTION reject_task_write();",
    )
    .execute(&fixture.db.pool)
    .await?;
    Ok(sqlx::query_scalar(
        "WITH process AS (
            INSERT INTO business_processes (org_id, event_type, name, draft_definition, draft_layout)
            VALUES ($1, 'MembershipExpired', 'Истечение', '{}', '{}')
            RETURNING id, event_type
         ), version AS (
            INSERT INTO business_process_versions
                (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
            SELECT $1, id, event_type, 1, $2, $3, '{}', $4 FROM process
            RETURNING id, process_id, event_type
         ), event AS (
            INSERT INTO domain_events (id, org_id, event_type, payload)
            SELECT gen_random_uuid(), $1, event_type, $5 FROM version RETURNING id
         )
         INSERT INTO business_process_runs
             (org_id, source_event_id, process_id, version_id, state, current_node_id, next_attempt_at, created_at)
         SELECT $1, event.id, process_id, version.id, 'READY', $6, $4, $4
         FROM event, version RETURNING id",
    )
    .bind(fixture.ctx.org_id)
    .bind(start)
    .bind(definition)
    .bind(NOW.to_sqlx())
    .bind(json!({ "type": "MembershipExpired", "membershipId": membership }))
    .bind(task)
    .fetch_one(&fixture.db.pool)
    .await?)
}

/// Сотрудник с логином внутри организации [owner].
async fn colleague(db: &TestDb, owner: &EmployeeCtx) -> anyhow::Result<EmployeeCtx> {
    let ctx = EmployeeCtx {
        user_id: UserId::generate(),
        branch_id: owner.branch_id,
        ..employee_ctx(owner.org_id)
    };
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
        .bind(ctx.user_id)
        .bind(ctx.user_id.to_string())
        .execute(&db.pool)
        .await?;
    db.insert_employee(&ctx).await?;
    Ok(ctx)
}

/// Выпускает токен действующей сессии, в том числе для проверки HTTP-отказа заблокированному.
async fn access_token(state: &AppState, ctx: &EmployeeCtx) -> anyhow::Result<String> {
    let session = sessions::open(
        &mut *state.db.acquire().await?,
        ctx.user_id,
        ctx.org_id,
        None,
        None,
        NOW,
        NOW,
    )
    .await?;
    let user = AuthUser {
        id: ctx.user_id,
        org_id: ctx.org_id,
        branch_id: ctx.branch_id,
        employee_id: ctx.employee.id,
        username: ctx.user_id.to_string(),
    };
    Ok(state
        .jwt
        .access_token(&user, session.id, Timestamp::from_second(4_950_149_103)?))
}

/// Открывает список уведомлений с локализацией HTTP-клиента.
async fn list(app: &Router, token: &str, lang: &str) -> anyhow::Result<(StatusCode, String)> {
    let request = Request::get("/api/notifications")
        .header("authorization", format!("Bearer {token}"))
        .header("accept-language", lang)
        .body(Body::empty())?;
    let response = app.clone().oneshot(request).await?;
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, 16 * 1024).await?;
    Ok((parts.status, std::str::from_utf8(&body)?.to_owned()))
}

#[tokio::test]
async fn failure_and_notification_are_atomic_and_visible_to_effective_managers()
-> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    let owner = &fixture.ctx;
    let role_member = colleague(&fixture.db, owner).await?;
    let granted = colleague(&fixture.db, owner).await?;
    let revoked = colleague(&fixture.db, owner).await?;
    let blocked = colleague(&fixture.db, owner).await?;
    let regular = colleague(&fixture.db, owner).await?;
    let mut foreign_owner = fixture.db.ctx().await?;
    foreign_owner.employee.is_owner = true;
    fixture.db.insert_employee(&foreign_owner).await?;

    let role: Uuid =
        sqlx::query_scalar("INSERT INTO roles (org_id, name) VALUES ($1, 'БП') RETURNING id")
            .bind(owner.org_id)
            .fetch_one(pool)
            .await?;
    sqlx::query("INSERT INTO role_permissions (role_id, permission_key) VALUES ($1, 'CAN_MANAGE_BUSINESS_PROCESSES')")
        .bind(role)
        .execute(pool)
        .await?;
    sqlx::query("INSERT INTO employee_roles (role_id, employee_id) VALUES ($1, $2), ($1, $3)")
        .bind(role)
        .bind(role_member.employee.id)
        .bind(revoked.employee.id)
        .execute(pool)
        .await?;
    sqlx::query(
        "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
         SELECT employee_id, 'CAN_MANAGE_BUSINESS_PROCESSES', granted
         FROM (VALUES ($1::uuid, TRUE), ($2, FALSE), ($3, TRUE), ($4, FALSE)) AS rules(employee_id, granted)",
    )
    .bind(granted.employee.id)
    .bind(revoked.employee.id)
    .bind(blocked.employee.id)
    .bind(owner.employee.id)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
        .bind(NOW.to_sqlx())
        .bind(blocked.employee.id)
        .execute(pool)
        .await?;

    let run = failing_run(&fixture).await?;
    sqlx::query(
        "ALTER TABLE notification_recipients ADD CONSTRAINT reject_recipients CHECK (false)",
    )
    .execute(pool)
    .await?;
    assert_eq!(
        run_one(pool, NOW)
            .await
            .err()
            .as_ref()
            .map(athletica_core::errors::AppError::code),
        Some("CONSTRAINT_VIOLATION"),
    );
    let (state, steps, notices): (String, i64, i64) = sqlx::query_as(
        "SELECT state, (SELECT count(*) FROM business_process_steps),
                (SELECT count(*) FROM notifications)
         FROM business_process_runs WHERE id = $1",
    )
    .bind(run)
    .fetch_one(pool)
    .await?;
    assert_eq!((state.as_str(), steps, notices), ("READY", 0, 0));
    sqlx::query("ALTER TABLE notification_recipients DROP CONSTRAINT reject_recipients")
        .execute(pool)
        .await?;

    assert!(run_one(pool, NOW).await?);
    let failure = || {
        sqlx::query_as::<_, (BusinessProcessFailureId, String, String)>(
            "SELECT s.last_failure_id, a.error_code, a.error_message
             FROM business_process_runs r
             JOIN business_process_steps s ON (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
             JOIN business_process_step_attempts a ON (a.org_id, a.step_id) = (s.org_id, s.id)
             WHERE r.id = $1 AND r.state = 'FAILED' AND s.state = 'FAILED' AND a.outcome = 'FAILED'",
        )
        .bind(run)
    };
    let saved = failure().fetch_one(pool).await?;
    assert_eq!(saved.1, "CONSTRAINT_VIOLATION");
    assert_eq!(saved.2, EXECUTION_TECHNICAL_FAILURE.ru);

    let state = Arc::new(AppState::new(
        &Config::from_lookup(|_| None)?,
        pool.clone(),
    )?);
    let app = server::app(Arc::clone(&state));
    for (employee, allowed, lang) in [
        (owner, true, "ru"),
        (&role_member, true, "en"),
        (&granted, true, "en"),
        (&revoked, false, "en"),
        (&blocked, false, "en"),
        (&regular, false, "en"),
        (&foreign_owner, false, "en"),
    ] {
        let token = access_token(&state, employee).await?;
        for _ in 0..2 {
            let (status, body) = list(&app, &token, lang).await?;
            if employee.employee.id == blocked.employee.id {
                assert_eq!(status, StatusCode::UNAUTHORIZED);
                continue;
            }
            assert_eq!(status, StatusCode::OK);
            assert!(!body.contains("private-test-secret"));
            assert!(!body.contains("SMTP trace"));
            assert!(!body.contains("SQL driver detail"));
            let response: Value = serde_json::from_str(&body)?;
            assert_eq!(response["unreadCount"], i32::from(allowed));
            let list = response["notifications"].as_array();
            assert_eq!(list.map(Vec::len), Some(usize::from(allowed)));
            if allowed {
                let notification = &response["notifications"][0];
                assert_eq!(
                    notification["subject"],
                    json!({ "type": "business_process_run", "id": run })
                );
                let expected_body = i18n::notifications::business_process_failed_body(
                    if lang == "ru" {
                        athletica_core::lang::Lang::Ru
                    } else {
                        athletica_core::lang::Lang::En
                    },
                    &saved.1,
                    if lang == "ru" {
                        EXECUTION_TECHNICAL_FAILURE.ru
                    } else {
                        EXECUTION_TECHNICAL_FAILURE.en
                    },
                );
                assert_eq!(notification["body"], expected_body);
            }
        }
    }

    assert!(!run_one(pool, NOW).await?);
    assert_eq!(failure().fetch_one(pool).await?, saved);
    let recipients: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_recipients")
        .fetch_one(pool)
        .await?;
    assert_eq!(recipients, 3);
    Ok(())
}

#[tokio::test]
async fn failure_is_recorded_without_active_managers() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let pool = &fixture.db.pool;
    sqlx::query("UPDATE employees SET blocked_at = $1 WHERE id = $2")
        .bind(NOW.to_sqlx())
        .bind(fixture.ctx.employee.id)
        .execute(pool)
        .await?;
    let run = failing_run(&fixture).await?;
    assert!(run_one(pool, NOW).await?);
    let notices: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM notifications)
         FROM business_process_runs r JOIN business_process_steps s ON s.run_id = r.id
         WHERE r.id = $1 AND r.state = 'FAILED' AND s.state = 'FAILED' AND s.last_failure_id IS NOT NULL",
    )
    .bind(run)
    .fetch_one(pool)
    .await?;
    assert_eq!(notices, 0);
    Ok(())
}
