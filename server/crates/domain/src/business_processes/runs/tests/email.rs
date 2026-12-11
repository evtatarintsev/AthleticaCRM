use athletica_core::enums::ContactType;

use crate::mail::outbox::{self, PendingEmail};
use crate::testing::MessagingFixture;

use super::manual_retry::current_failure;
use super::*;

async fn fixture() -> anyhow::Result<RunFixture> {
    RunFixture::with_graph(|start, [extend, email, close, end, _]| {
        (
            extend,
            json!([
                { "type": "start", "id": start, "next": extend },
                { "type": "membership_extend", "id": extend, "next": email, "days": 7,
                  "reason": [{ "type": "text", "text": "Продление" }] },
                { "type": "email_send", "id": email, "next": close,
                  "recipient": { "type": "client_primary_email" },
                  "subject": [{ "type": "field", "field": "client_name" }],
                  "text": [{ "type": "field", "field": "client_name" }] },
                { "type": "membership_close", "id": close, "next": end },
                { "type": "end", "id": end }
            ]),
        )
    })
    .await
}

async fn assert_waiting(fixture: &RunFixture) -> anyhow::Result<OrgEmailId> {
    let rows: Vec<OrgEmailId> = sqlx::query_scalar(
        "SELECT m.id FROM org_emails m
         JOIN business_process_steps s ON (s.org_id, s.email_id) = (m.org_id, m.id)
         JOIN business_process_runs r ON (r.org_id, r.id, r.current_node_id) = (s.org_id, s.run_id, s.node_id)
         JOIN business_process_step_attempts a
           ON (a.org_id, a.step_id, a.attempt_number) = (s.org_id, s.id, s.attempt_count)
         WHERE r.id = $1 AND r.state = 'WAITING_EMAIL' AND s.state = 'WAITING_EMAIL'
           AND r.finished_at IS NULL AND s.finished_at IS NULL AND s.last_failure_id IS NULL
           AND a.finished_at IS NULL AND a.outcome IS NULL AND m.status = 'PENDING'",
    )
    .bind(fixture.run_id)
    .fetch_all(fixture.pool())
    .await?;
    assert_eq!(rows.len(), 1);
    let email_count: i64 = sqlx::query_scalar("SELECT count(*) FROM org_emails")
        .fetch_one(fixture.pool())
        .await?;
    assert_eq!(email_count, 1);
    Ok(rows[0])
}

async fn retry(
    fixture: &RunFixture,
    tx: &mut Transaction<'_, Postgres>,
    failure_id: BusinessProcessFailureId,
) -> Result<(), AppError> {
    retry_run(
        &fixture.membership.ctx,
        tx,
        fixture.run_id,
        failure_id,
        fixture.now,
    )
    .await
}

async fn claim(conn: &mut PgConnection) -> anyhow::Result<PendingEmail> {
    let mut pending = outbox::claim_pending(conn, 2, Duration::from_secs(60)).await?;
    assert_eq!(pending.len(), 1);
    Ok(pending.remove(0))
}

#[tokio::test]
async fn email_is_prepared_on_retry_and_waits_for_sent_across_restarts() -> anyhow::Result<()> {
    let fixture = fixture().await?;
    let pool = fixture.pool();
    assert!(run_one(pool, fixture.now).await?);
    let previous_step = fixture.branch_result().await?;
    assert!(run_one(pool, fixture.now).await?);
    let (step_id, failure_id) = current_failure(&fixture).await?;
    let error: String = sqlx::query_scalar(
        "SELECT error_code FROM business_process_step_attempts WHERE step_id = $1",
    )
    .bind(step_id)
    .fetch_one(pool)
    .await?;
    assert_eq!(error, "BUSINESS_PROCESS_EMAIL_ADDRESS");
    let email_count: i64 = sqlx::query_scalar("SELECT count(*) FROM org_emails")
        .fetch_one(pool)
        .await?;
    assert_eq!(email_count, 0);

    MessagingFixture::new(pool)
        .contact(
            fixture.membership.ctx.org_id,
            fixture.client_id,
            ContactType::Email,
            "added@example.org",
        )
        .await;
    let mut tx = pool.begin().await?;
    retry(&fixture, &mut tx, failure_id).await?;
    tx.commit().await?;
    assert!(run_one(pool, fixture.now).await?);
    let email_id = assert_waiting(&fixture).await?;

    let options = (*pool.connect_options()).clone();
    let restarted = PgPool::connect_with(options.clone()).await?;
    assert!(!run_one(&restarted, fixture.now).await?);
    let mut conn = restarted.acquire().await?;
    let pending = claim(&mut conn).await?;
    assert_eq!(pending.id, email_id);
    assert_eq!(pending.email.to, ["added@example.org"]);
    assert!(!run_one(&restarted, fixture.now).await?);
    outbox::mark_sent(&mut conn, &pending).await?;
    drop(conn);
    restarted.close().await;

    let restarted = PgPool::connect_with(options).await?;
    let sent_at = fixture.now.checked_add(jiff::Span::new().minutes(1))?;
    assert!(run_one(&restarted, sent_at).await?);
    let (started_at, finished_at, outcome): (jiff_sqlx::Timestamp, jiff_sqlx::Timestamp, String) =
        sqlx::query_as(
            "SELECT started_at, finished_at, outcome FROM business_process_step_attempts
             WHERE step_id = $1 AND attempt_number = 2",
        )
        .bind(step_id)
        .fetch_one(&restarted)
        .await?;
    assert_eq!(
        (started_at.to_jiff(), finished_at.to_jiff()),
        (fixture.now, sent_at)
    );
    assert_eq!(outcome, "SUCCEEDED");
    assert!(run_one(&restarted, sent_at).await?);
    assert!(run_one(&restarted, sent_at).await?);
    assert!(!run_one(&restarted, sent_at).await?);
    assert_eq!(fixture.branch_result().await?, previous_step);
    let (count, sent_count): (i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE id = $1 AND status = 'SENT' AND attempt_count = 1)
         FROM org_emails",
    )
    .bind(email_id)
    .fetch_one(&restarted)
    .await?;
    assert_eq!((count, sent_count), (1, 1));
    restarted.close().await;
    Ok(())
}

#[tokio::test]
async fn sent_email_on_unsupported_version_records_failure_and_unblocks_queue() -> anyhow::Result<()>
{
    let fixture = fixture().await?;
    let pool = fixture.pool();
    MessagingFixture::new(pool)
        .contact(
            fixture.membership.ctx.org_id,
            fixture.client_id,
            ContactType::Email,
            "sent@example.org",
        )
        .await;
    assert!(run_one(pool, fixture.now).await?);
    assert!(run_one(pool, fixture.now).await?);
    let email_id = assert_waiting(&fixture).await?;
    let mut conn = pool.acquire().await?;
    let sent = claim(&mut conn).await?;
    outbox::mark_sent(&mut conn, &sent).await?;
    let original_version: BusinessProcessVersionId =
        sqlx::query_scalar("SELECT version_id FROM business_process_runs WHERE id = $1")
            .bind(fixture.run_id)
            .fetch_one(pool)
            .await?;
    let unsupported: BusinessProcessVersionId = sqlx::query_scalar(
        "INSERT INTO business_process_versions
             (org_id, process_id, event_type, version_number, start_node_id, definition, layout, published_at)
         SELECT org_id, process_id, event_type, 2, start_node_id,
                jsonb_set(definition, '{schemaVersion}', '99'), layout, published_at
         FROM business_process_versions WHERE id = $1 RETURNING id",
    )
    .bind(original_version)
    .fetch_one(pool)
    .await?;
    sqlx::query("UPDATE business_process_runs SET version_id = $2 WHERE id = $1")
        .bind(fixture.run_id)
        .bind(unsupported)
        .execute(pool)
        .await?;
    let next_run: BusinessProcessRunId = sqlx::query_scalar(
        "WITH event AS (
             INSERT INTO domain_events (id, org_id, event_type, payload)
             SELECT uuidv7(), e.org_id, e.event_type, e.payload
             FROM business_process_runs r JOIN domain_events e ON e.id = r.source_event_id
             WHERE r.id = $1 RETURNING id, org_id
         )
         INSERT INTO business_process_runs
             (org_id, source_event_id, process_id, version_id, state, current_node_id, created_at)
         SELECT e.org_id, e.id, v.process_id, v.id, 'READY', $3, $4
         FROM event e JOIN business_process_versions v ON v.id = $2
         RETURNING id",
    )
    .bind(fixture.run_id)
    .bind(original_version)
    .bind(fixture.nodes[3])
    .bind(fixture.now.to_sqlx())
    .fetch_one(pool)
    .await?;

    assert!(run_one(pool, fixture.now).await?);
    let (step_id, failure_id) = current_failure(&fixture).await?;
    let attempt: (String, String) = sqlx::query_as(
        "SELECT outcome, error_code FROM business_process_step_attempts WHERE step_id = $1",
    )
    .bind(step_id)
    .fetch_one(pool)
    .await?;
    assert_eq!(
        attempt,
        ("FAILED".into(), "BUSINESS_PROCESS_DEFINITION".into())
    );
    assert!(run_one(pool, fixture.now).await?);
    let next_state: String =
        sqlx::query_scalar("SELECT state FROM business_process_runs WHERE id = $1")
            .bind(next_run)
            .fetch_one(pool)
            .await?;
    assert_eq!(next_state, "SUCCEEDED");

    let mut tx = pool.begin().await?;
    retry(&fixture, &mut tx, failure_id).await?;
    tx.commit().await?;
    assert!(
        outbox::claim_pending(&mut conn, 1, Duration::from_secs(60))
            .await?
            .is_empty()
    );
    assert!(run_one(pool, fixture.now).await?);
    let (_, second_failure) = current_failure(&fixture).await?;
    assert_ne!(failure_id, second_failure);
    let stored_status: String = sqlx::query_scalar("SELECT status FROM org_emails WHERE id = $1")
        .bind(email_id)
        .fetch_one(pool)
        .await?;
    assert_eq!(stored_status, "SENT");
    Ok(())
}

#[tokio::test]
async fn smtp_failure_restarts_delivery_of_the_same_email_and_preserves_attempts()
-> anyhow::Result<()> {
    let fixture = fixture().await?;
    let pool = fixture.pool();
    let contact = MessagingFixture::new(pool)
        .contact(
            fixture.membership.ctx.org_id,
            fixture.client_id,
            ContactType::Email,
            "original@example.org",
        )
        .await;
    assert!(run_one(pool, fixture.now).await?);
    let previous_step = fixture.branch_result().await?;
    assert!(run_one(pool, fixture.now).await?);
    let email_id = assert_waiting(&fixture).await?;
    let mut conn = pool.acquire().await?;
    let first = claim(&mut conn).await?;
    assert_eq!(first.id, email_id);
    let mut pending = first.clone();
    for failed in 0..4 {
        assert_eq!(pending.attempt_count, failed);
        outbox::retry_later(&mut conn, &pending, Duration::ZERO).await?;
        assert!(!run_one(pool, fixture.now).await?);
        pending = claim(&mut conn).await?;
        assert_eq!(pending.id, first.id);
        assert_eq!(pending.email, first.email);
    }
    assert_eq!(pending.attempt_count, 4);
    outbox::mark_failed(&mut conn, &pending, "SMTP internal trace: secret").await?;
    assert!(run_one(pool, fixture.now).await?);
    assert!(!run_one(pool, fixture.now).await?);
    let (step_id, failure_id) = current_failure(&fixture).await?;

    sqlx::query("UPDATE client_contacts SET value = 'changed@example.org' WHERE id = $1")
        .bind(contact)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE clients SET name = 'Новое имя' WHERE id = $1")
        .bind(fixture.client_id)
        .execute(&mut *conn)
        .await?;

    let mut tx = pool.begin().await?;
    retry(&fixture, &mut tx, failure_id).await?;
    tx.rollback().await?;
    assert_eq!(current_failure(&fixture).await?, (step_id, failure_id));
    assert!(
        outbox::claim_pending(&mut conn, 1, Duration::from_secs(60))
            .await?
            .is_empty()
    );

    let mut tx = pool.begin().await?;
    retry(&fixture, &mut tx, failure_id).await?;
    tx.commit().await?;
    assert_eq!(assert_waiting(&fixture).await?, email_id);
    let resent = claim(&mut conn).await?;
    assert_eq!(resent.attempt_count, 0);
    assert_eq!(resent.id, first.id);
    assert_eq!(resent.email, first.email);
    outbox::mark_sent(&mut conn, &resent).await?;
    assert!(run_one(pool, fixture.now).await?);

    let attempts: Vec<(i32, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT attempt_number, outcome, error_code, error_message FROM business_process_step_attempts
         WHERE step_id = $1 ORDER BY attempt_number",
    )
    .bind(step_id)
    .fetch_all(pool)
    .await?;
    assert_eq!(
        attempts,
        [
            (
                1,
                "FAILED".into(),
                Some("BUSINESS_PROCESS_EMAIL_SEND_FAILED".into()),
                Some(i18n::business_processes::EMAIL_SEND_FAILED.ru.into()),
            ),
            (2, "SUCCEEDED".into(), None, None),
        ]
    );
    assert_eq!(fixture.branch_result().await?, previous_step);
    Ok(())
}

#[tokio::test]
async fn stale_smtp_observer_preserves_the_attempt_opened_by_manual_retry() -> anyhow::Result<()> {
    observe_during_manual_retry(false).await
}

#[tokio::test]
async fn stale_smtp_observer_finishes_the_current_attempt_when_retry_is_already_sent()
-> anyhow::Result<()> {
    observe_during_manual_retry(true).await
}

async fn observe_during_manual_retry(sent_before_unlock: bool) -> anyhow::Result<()> {
    let fixture = fixture().await?;
    let pool = fixture.pool();
    MessagingFixture::new(pool)
        .contact(
            fixture.membership.ctx.org_id,
            fixture.client_id,
            ContactType::Email,
            "retry@example.org",
        )
        .await;
    assert!(run_one(pool, fixture.now).await?);
    assert!(run_one(pool, fixture.now).await?);
    let email_id = assert_waiting(&fixture).await?;
    let mut conn = pool.acquire().await?;
    let pending = claim(&mut conn).await?;
    outbox::mark_failed(&mut conn, &pending, "SMTP unavailable").await?;
    drop(conn);

    let mut gate = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(56, 1)")
        .execute(&mut *gate)
        .await?;
    let observer_pool = PgPool::connect_with((*pool.connect_options()).clone()).await?;
    let mut observer = observer_pool.begin().await?;
    // Только этот наблюдатель ждёт на чтении письма, пока другой воркер и администратор меняют запуск.
    sqlx::query(
        "CREATE TEMP VIEW org_emails AS SELECT * FROM public.org_emails
         WHERE pg_advisory_xact_lock(56, 1)::text = ''",
    )
    .execute(&mut *observer)
    .await?;
    let observer_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *observer)
        .await?;

    let later = fixture.now.checked_add(jiff::Span::new().minutes(1))?;
    let observe = async {
        Ok::<_, anyhow::Error>(super::super::email::observe_one(&mut observer, later).await?)
    };
    let fail_then_retry = async {
        timeout(Duration::from_secs(5), async {
            loop {
                let blocked: bool =
                    sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1)) > 0")
                        .bind(observer_pid)
                        .fetch_one(pool)
                        .await?;
                if blocked {
                    return Ok::<_, sqlx::Error>(());
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await??;
        assert!(run_one(pool, fixture.now).await?);
        let (step_id, failure_id) = current_failure(&fixture).await?;
        let mut tx = pool.begin().await?;
        retry(&fixture, &mut tx, failure_id).await?;
        tx.commit().await?;
        if sent_before_unlock {
            let mut conn = pool.acquire().await?;
            let resent = claim(&mut conn).await?;
            assert_eq!(resent.id, email_id);
            outbox::mark_sent(&mut conn, &resent).await?;
        }
        gate.commit().await?;
        Ok::<_, anyhow::Error>(step_id)
    };
    let (observed, step_id) = tokio::try_join!(observe, fail_then_retry)?;
    observer.commit().await?;
    observer_pool.close().await;
    assert_eq!(observed, sent_before_unlock);
    if !sent_before_unlock {
        assert_eq!(assert_waiting(&fixture).await?, email_id);
        let mut conn = pool.acquire().await?;
        let resent = claim(&mut conn).await?;
        outbox::mark_sent(&mut conn, &resent).await?;
        assert!(run_one(pool, later).await?);
    }
    let attempts: Vec<(i32, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT attempt_number, outcome, finished_at FROM business_process_step_attempts
         WHERE step_id = $1 ORDER BY attempt_number",
    )
    .bind(step_id)
    .fetch_all(pool)
    .await?;
    let outcomes: Vec<_> = attempts
        .into_iter()
        .map(|(number, outcome, finished)| (number, outcome, finished.to_jiff()))
        .collect();
    assert_eq!(
        outcomes,
        [
            (1, "FAILED".into(), fixture.now),
            (2, "SUCCEEDED".into(), later)
        ]
    );
    Ok(())
}
