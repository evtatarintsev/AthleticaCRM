//! Неделимость публикации истечения и восстановление запуска через CRM.

use std::sync::Arc;

use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessRunId, BusinessProcessVersionId, MembershipId};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use domain::auth::{AuthUser, sessions};
use domain::business_processes::{publication, templates};
use domain::events::{DomainEvent, outbox};
use domain::testing::{Issue, MembershipFixture};
use jiff::SignedDuration;
use jiff::civil::date;
use serde_json::{Value, json};
use server::config::Config;
use server::state::AppState;
use server::workers::{events::EventBus, memberships};
use tower::ServiceExt;
use uuid::Uuid;

/// Просроченный абонемент в организации с опубликованным процессом закрытия.
struct Fixture {
    membership: MembershipFixture,
    id: MembershipId,
    version: BusinessProcessVersionId,
    state: Arc<AppState>,
}

impl Fixture {
    /// Выдаёт абонемент с заведомо истекшим сроком и включает процесс.
    async fn new() -> anyhow::Result<Self> {
        let membership = MembershipFixture::new().await?;
        let pool = &membership.db.pool;
        let client = membership.client().await?;
        let id = membership
            .issue(
                client,
                Issue {
                    issued_on: date(2020, 10, 16),
                    ..Issue::default()
                },
            )
            .await?
            .terms()
            .id;
        let state = Arc::new(AppState::new(
            &Config::from_lookup(|_| None)?,
            pool.clone(),
        )?);
        let ctx = &membership.ctx;
        let mut tx = pool.begin().await?;
        let draft = templates::install_template(
            ctx.into(),
            &mut tx,
            templates::Template::CloseExpired,
            ctx.lang,
        )
        .await?;
        let version =
            publication::publish(ctx, &mut tx, draft.id, draft.revision, 0, state.clock.now())
                .await?
                .version_id;
        tx.commit().await?;
        Ok(Self {
            membership,
            id,
            version,
            state,
        })
    }

    /// Отметка источника и число событий и запусков организации.
    async fn publication(&self) -> anyhow::Result<(bool, i64, i64)> {
        Ok(sqlx::query_as(
            "SELECT expiration_reported_at IS NOT NULL,
                    (SELECT count(*) FROM domain_events WHERE org_id = $1 AND event_type = 'MembershipExpired'),
                    (SELECT count(*) FROM business_process_runs WHERE org_id = $1)
             FROM memberships WHERE org_id = $1 AND id = $2",
        )
        .bind(self.membership.ctx.org_id)
        .bind(self.id)
        .fetch_one(&self.state.db)
        .await?)
    }

    /// Связанные событие и запуск с закреплённой при публикации версией.
    async fn run(&self) -> anyhow::Result<(Uuid, BusinessProcessRunId)> {
        Ok(sqlx::query_as(
            "SELECT e.id, r.id FROM domain_events e
             JOIN business_process_runs r ON (r.org_id, r.source_event_id) = (e.org_id, e.id)
             WHERE e.org_id = $1 AND e.event_type = 'MembershipExpired'
               AND e.payload->>'membershipId' = $2 AND r.version_id = $3",
        )
        .bind(self.membership.ctx.org_id)
        .bind(self.id.to_string())
        .bind(self.version)
        .fetch_one(&self.state.db)
        .await?)
    }

    /// Выпускает токен действующей сессии владельца для маршрутов CRM.
    async fn owner_token(&self) -> anyhow::Result<String> {
        let ctx = &self.membership.ctx;
        let now = self.state.clock.now();
        let session = sessions::open(
            &mut *self.state.db.acquire().await?,
            ctx.user_id,
            ctx.org_id,
            None,
            None,
            now,
            now,
        )
        .await?;
        let user = AuthUser {
            id: ctx.user_id,
            org_id: ctx.org_id,
            branch_id: ctx.branch_id,
            employee_id: ctx.employee.id,
            username: ctx.user_id.to_string(),
        };
        Ok(self.state.jwt.access_token(
            &user,
            session.id,
            now.checked_add(SignedDuration::from_hours(1))?,
        ))
    }
}

/// Запрос к маршруту CRM с токеном администратора и проверкой ответа.
async fn request(
    app: &axum::Router,
    token: &str,
    path: &str,
    body: Option<Value>,
) -> anyhow::Result<Value> {
    let (request, body) = match body {
        Some(body) => (
            Request::post(path).header("content-type", "application/json"),
            Body::from(body.to_string()),
        ),
        None => (Request::get(path), Body::empty()),
    };
    let response = app
        .clone()
        .oneshot(
            request
                .header("authorization", format!("Bearer {token}"))
                .body(body)?,
        )
        .await?;
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, 64 * 1024).await?;
    assert_eq!(
        parts.status,
        StatusCode::OK,
        "{path}: {}",
        String::from_utf8_lossy(&bytes)
    );
    Ok(if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    })
}

/// Внедряет отказ [trigger], проверяет полный откат и повтор через планировщик.
async fn assert_publication_rolls_back(trigger: &str) -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    // Последовательность переживает откат и подтверждает, что планировщик дошёл до точки отказа.
    sqlx::raw_sql(
        "CREATE SEQUENCE publication_fault_hits;
         CREATE FUNCTION reject_publication() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             IF TG_TABLE_NAME = 'business_process_runs' THEN
                 IF NOT EXISTS (
                     SELECT 1 FROM domain_events WHERE org_id = NEW.org_id AND id = NEW.source_event_id
                 ) THEN
                     RAISE EXCEPTION 'Событие ещё не записано';
                 END IF;
             ELSIF TG_TABLE_NAME = 'memberships' THEN
                 IF NOT EXISTS (
                     SELECT 1 FROM domain_events e
                     JOIN business_process_runs r ON (r.org_id, r.source_event_id) = (e.org_id, e.id)
                     WHERE e.org_id = NEW.org_id AND e.payload->>'membershipId' = NEW.id::text
                 ) THEN
                     RAISE EXCEPTION 'Запуск ещё не записан';
                 END IF;
             END IF;
             PERFORM nextval('publication_fault_hits');
             RAISE EXCEPTION 'Проверочный отказ публикации' USING ERRCODE = '23514';
         END;
         $$;",
    )
    .execute(pool)
    .await?;
    sqlx::query(trigger).execute(pool).await?;

    fixture.state.workers.run_job_once(memberships::JOB).await?;
    let fault_hits: (i64, bool) =
        sqlx::query_as("SELECT last_value, is_called FROM publication_fault_hits")
            .fetch_one(pool)
            .await?;
    assert_eq!(fault_hits, (1, true));
    assert_eq!(fixture.publication().await?, (false, 0, 0));

    sqlx::query("DROP FUNCTION reject_publication() CASCADE")
        .execute(pool)
        .await?;
    fixture.state.workers.run_job_once(memberships::JOB).await?;
    assert_eq!(fixture.publication().await?, (true, 1, 1));
    fixture.run().await?;
    Ok(())
}

/// Ошибка после вставки события отменяет публикацию.
#[tokio::test]
async fn expiration_rolls_back_after_event_insert() -> anyhow::Result<()> {
    assert_publication_rolls_back(
        "CREATE TRIGGER reject_event AFTER INSERT ON domain_events
         FOR EACH ROW WHEN (NEW.event_type = 'MembershipExpired') EXECUTE FUNCTION reject_publication()",
    ).await
}

/// Ошибка вставки запуска отменяет также событие.
#[tokio::test]
async fn expiration_rolls_back_when_run_insert_fails() -> anyhow::Result<()> {
    assert_publication_rolls_back(
        "CREATE TRIGGER reject_run BEFORE INSERT ON business_process_runs
         FOR EACH ROW EXECUTE FUNCTION reject_publication()",
    )
    .await
}

/// Ошибка перед записью отметки отменяет также подготовленный запуск.
#[tokio::test]
async fn expiration_rolls_back_before_source_is_marked() -> anyhow::Result<()> {
    assert_publication_rolls_back(
        "CREATE TRIGGER reject_marker BEFORE UPDATE OF expiration_reported_at ON memberships
         FOR EACH ROW WHEN (NEW.expiration_reported_at IS NOT NULL) EXECUTE FUNCTION reject_publication()",
    ).await
}

/// Повторный календарный проход находит зафиксированный факт без подтверждения прошлого прохода.
#[tokio::test]
async fn expiration_recheck_after_lost_commit_ack_keeps_the_same_run() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let job = memberships::JOB;
    // Повторный проход получает только сохранённое состояние после фиксации.
    let _lost_acknowledgement = fixture.state.workers.run_job_once(job).await;
    assert_eq!(fixture.publication().await?, (true, 1, 1));
    let committed = fixture.run().await?;

    fixture.state.workers.run_job_once(job).await?;
    assert_eq!(fixture.publication().await?, (true, 1, 1));
    assert_eq!(fixture.run().await?, committed);

    let app = server::app(fixture.state.clone());
    let token = fixture.owner_token().await?;
    let path = format!("/api/business-processes/runs/detail?id={}", committed.1);
    let ready = request(&app, &token, &path, None).await?;
    assert_eq!(ready["run"]["state"], "READY");
    assert_eq!(ready["run"]["source"]["membershipId"], json!(fixture.id));
    assert_eq!(ready["version"]["id"], json!(fixture.version));
    assert_eq!(ready["steps"], json!([]));
    Ok(())
}

/// Отказавшая доставка не мешает старту БП, уведомлению владельца или ручному повтору.
#[tokio::test]
async fn failed_outbox_does_not_prevent_start_failure_and_crm_retry() -> anyhow::Result<()> {
    let fixture = Fixture::new().await?;
    let pool = &fixture.state.db;
    fixture.state.workers.run_job_once(memberships::JOB).await?;
    let (event, run) = fixture.run().await?;
    let membership_id = fixture.id;
    let mut bus = EventBus::default();
    bus.on("MembershipExpired", move |_, received| Box::pin(async move {
        assert!(matches!(received, DomainEvent::MembershipExpired { membership_id: id } if id == membership_id));
        Err(AppError::domain("TEST_SUBSCRIBER_FAILURE", "Отказ подписчика"))
    }));
    // Ускоряем только таймер доставки, оставляя подсчёт попыток воркеру.
    let make_delivery_due = || {
        sqlx::query("UPDATE domain_events SET next_attempt_at = '-infinity' WHERE id = $1")
            .bind(event)
            .execute(pool)
    };
    for attempt in 1..=12 {
        make_delivery_due().await?;
        assert_eq!(bus.process_batch(pool).await?, 1);
        let actual: (i32, bool, bool, String) = sqlx::query_as(
            "SELECT retry_count, processed_at IS NOT NULL, failed_at IS NOT NULL, last_error
             FROM domain_events WHERE id = $1",
        )
        .bind(event)
        .fetch_one(pool)
        .await?;
        assert_eq!(
            actual,
            (
                attempt,
                false,
                attempt == 12,
                "TEST_SUBSCRIBER_FAILURE: Отказ подписчика".into()
            )
        );
    }
    make_delivery_due().await?;
    assert_eq!(bus.process_batch(pool).await?, 0);
    let attempts: i32 = sqlx::query_scalar("SELECT retry_count FROM domain_events WHERE id = $1")
        .bind(event)
        .fetch_one(pool)
        .await?;
    assert_eq!(attempts, 12);
    assert_eq!(fixture.publication().await?, (true, 1, 1));

    let app = server::app(fixture.state.clone());
    let token = fixture.owner_token().await?;
    let path = format!("/api/business-processes/runs/detail?id={run}");
    let ready = request(&app, &token, &path, None).await?;
    assert_eq!(ready["run"]["state"], "READY");
    assert_eq!(ready["steps"], json!([]));

    // Повреждение сохранённого источника моделирует устранимый отказ самого узла «Начало».
    sqlx::query("UPDATE domain_events SET payload = payload - 'membershipId' WHERE id = $1")
        .bind(event)
        .execute(pool)
        .await?;
    fixture.state.workers.drain().await?;
    let failed = request(&app, &token, &path, None).await?;
    let start_node = &ready["version"]["definition"]["startNodeId"];
    assert_eq!(failed["run"]["state"], "FAILED");
    assert_eq!(&failed["currentNodeId"], start_node);
    assert_eq!(failed["steps"].as_array().map(Vec::len), Some(1));
    let first_step = &failed["steps"][0];
    assert_eq!(&first_step["nodeId"], start_node);
    assert_eq!(first_step["state"], "FAILED");
    let first_attempt = &first_step["attempts"][0];
    assert_eq!(
        first_attempt["error"]["code"],
        "BUSINESS_PROCESS_SOURCE_EVENT"
    );
    let failure = &first_step["lastFailureId"];
    assert!(failure.is_string());

    let notices = request(&app, &token, "/api/notifications", None).await?;
    assert_eq!(notices["unreadCount"], 1);
    assert_eq!(
        notices["notifications"][0]["subject"],
        json!({"type": "business_process_run", "id": run})
    );

    sqlx::query("UPDATE domain_events SET payload = payload || $2 WHERE id = $1")
        .bind(event)
        .bind(json!({"membershipId": fixture.id}))
        .execute(pool)
        .await?;
    request(
        &app,
        &token,
        "/api/business-processes/runs/retry",
        Some(json!({"runId": run, "lastFailureId": failure})),
    )
    .await?;
    fixture.state.workers.drain().await?;

    let succeeded = request(&app, &token, &path, None).await?;
    assert_eq!(succeeded["run"]["state"], "SUCCEEDED");
    assert_eq!(succeeded["version"]["id"], json!(fixture.version));
    let retried = succeeded["steps"]
        .as_array()
        .expect("шаги запуска")
        .iter()
        .find(|step| &step["nodeId"] == start_node)
        .expect("начальный шаг");
    assert_eq!(retried["state"], "SUCCEEDED");
    assert_eq!(retried["attempts"].as_array().map(Vec::len), Some(2));
    assert_eq!(&retried["attempts"][0], first_attempt);
    assert_eq!(retried["attempts"][1]["attemptNumber"], 2);
    assert_eq!(retried["attempts"][1]["outcome"], "SUCCEEDED");
    let (state, still_failed): (String, bool) = sqlx::query_as(
        "SELECT m.state, e.failed_at IS NOT NULL FROM memberships m, domain_events e
         WHERE m.id = $1 AND e.id = $2",
    )
    .bind(fixture.id)
    .bind(event)
    .fetch_one(pool)
    .await?;
    assert_eq!((state.as_str(), still_failed), ("CLOSED", true));

    let mut conn = pool.acquire().await?;
    assert_eq!(
        outbox::retry_failed(&mut conn, Some(fixture.membership.ctx.org_id), Some(event)).await?,
        1
    );
    drop(conn);
    fixture.state.workers.drain().await?;
    let processed: bool =
        sqlx::query_scalar("SELECT processed_at IS NOT NULL FROM domain_events WHERE id = $1")
            .bind(event)
            .fetch_one(pool)
            .await?;
    assert!(processed);
    assert_eq!(fixture.publication().await?, (true, 1, 1));
    assert_eq!(request(&app, &token, &path, None).await?, succeeded);
    Ok(())
}
