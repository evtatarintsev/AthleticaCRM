//! Повторы локального шага с настоящей ошибкой SQL внутри savepoint.

use super::*;
use athletica_core::clock::{Clock, SystemClock};
use i18n::business_processes::EXECUTION_TECHNICAL_FAILURE;
use jiff::Span;

/// Отклоняет запись задачи уже после вставки строки внутри шага.
pub(super) async fn reject_task(pool: &PgPool, sqlstate: &str) -> anyhow::Result<()> {
    sqlx::raw_sql(&format!(
        "CREATE FUNCTION reject_process_task() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             RAISE EXCEPTION 'внутренняя диагностика' USING ERRCODE = TG_ARGV[0];
         END;
         $$;
         CREATE TRIGGER reject_process_task AFTER INSERT ON tasks
         FOR EACH ROW EXECUTE FUNCTION reject_process_task('{sqlstate}');"
    ))
    .execute(pool)
    .await?;
    Ok(())
}

/// Проверяет состояние отказавшей попытки, указатель и отсутствие доменного эффекта.
async fn assert_failed_attempt(
    fixture: &RunFixture,
    count: i32,
    now: Timestamp,
    retry_window: Option<(Timestamp, Timestamp)>,
    code: &str,
) -> anyhow::Result<()> {
    let task_node = fixture.nodes[1];
    let terminal = retry_window.is_none();
    let (scheduled, finished): (jiff_sqlx::Timestamp, Option<jiff_sqlx::Timestamp>) =
        sqlx::query_as(
            "SELECT next_attempt_at, finished_at FROM business_process_runs
             WHERE id = $1 AND current_node_id = $2 AND state = $3 AND started_at = $4",
        )
        .bind(fixture.run_id)
        .bind(task_node)
        .bind(if terminal { "FAILED" } else { "READY" })
        .bind(fixture.now.to_sqlx())
        .fetch_one(fixture.pool())
        .await?;
    if let Some((earliest, latest)) = retry_window {
        assert!((earliest..=latest).contains(&scheduled.to_jiff()));
    }
    assert_eq!(finished.map(|time| time.to_jiff()), terminal.then_some(now));

    let attempts: Vec<i32> = sqlx::query_scalar(
        "SELECT a.attempt_number FROM business_process_steps s
         JOIN business_process_step_attempts a ON (a.org_id, a.step_id) = (s.org_id, s.id)
         WHERE s.run_id = $1 AND s.node_id = $2 AND s.attempt_count = $3 AND s.state = $4
           AND a.outcome = 'FAILED' AND a.error_code = $5 AND a.error_message = $6
           AND a.started_at = a.finished_at AND (a.attempt_number < $3 OR a.finished_at = $7)
           AND s.result IS NULL
           AND (s.last_failure_id IS NOT NULL) = ($4 = 'FAILED')
           AND s.finished_at IS NOT DISTINCT FROM CASE WHEN $4 = 'FAILED' THEN $7 END
         ORDER BY a.attempt_number",
    )
    .bind(fixture.run_id)
    .bind(task_node)
    .bind(count)
    .bind(if terminal { "FAILED" } else { "PENDING" })
    .bind(code)
    .bind(EXECUTION_TECHNICAL_FAILURE.get(Lang::Ru))
    .bind(now.to_sqlx())
    .fetch_all(fixture.pool())
    .await?;
    assert_eq!(attempts, (1..=count).collect::<Vec<_>>());
    let task_count: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE client_id = $1")
        .bind(fixture.client_id)
        .fetch_one(fixture.pool())
        .await?;
    assert_eq!(task_count, 0);
    let notification_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifications
         WHERE content->>'kind' = 'business_process_failed' AND content->>'runId' = $1",
    )
    .bind(fixture.run_id.to_string())
    .fetch_one(fixture.pool())
    .await?;
    assert_eq!(notification_count, i64::from(terminal));
    Ok(())
}

#[tokio::test]
async fn permanent_sql_error_finishes_on_the_first_attempt() -> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    reject_task(fixture.pool(), "23514").await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    assert_failed_attempt(&fixture, 1, fixture.now, None, "CONSTRAINT_VIOLATION").await?;
    let later = fixture.now.checked_add(Span::new().hours(2))?;
    assert!(!run_one(fixture.pool(), later).await?);
    Ok(())
}

#[tokio::test]
async fn transient_sql_error_doubles_delay_up_to_an_hour_and_exhausts_budget() -> anyhow::Result<()>
{
    let fixture = RunFixture::new().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    reject_task(fixture.pool(), "55P03").await?;
    let mut now = fixture.now;
    for (count, delay) in (1..=11).zip([10, 20, 40, 80, 160, 320, 640, 1280, 2560, 3600, 3600]) {
        let delay = Span::new().seconds(delay);
        let earliest = SystemClock
            .now()
            .checked_sub(Span::new().seconds(1))?
            .checked_add(delay)?;
        assert!(run_one(fixture.pool(), now).await?);
        let latest = SystemClock
            .now()
            .checked_add(Span::new().seconds(1))?
            .checked_add(delay)?;
        assert_failed_attempt(
            &fixture,
            count,
            now,
            Some((earliest, latest)),
            "INTERNAL_ERROR",
        )
        .await?;
        now = now.checked_add(delay)?;
        assert!(!run_one(fixture.pool(), now).await?);
        fixture.make_retry_due().await?;
    }
    assert!(run_one(fixture.pool(), now).await?);
    assert_failed_attempt(&fixture, 12, now, None, "INTERNAL_ERROR").await?;
    assert!(!run_one(fixture.pool(), now.checked_add(Span::new().hours(2))?).await?);
    Ok(())
}

#[tokio::test]
async fn restarted_worker_preserves_progress_and_continues_after_successful_retry()
-> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    let [_, task, notification, close, _] = fixture.nodes;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let previous_result = fixture.branch_result().await?;
    reject_task(fixture.pool(), "55P03").await?;
    let earliest = SystemClock.now().checked_add(Span::new().seconds(9))?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let latest = SystemClock.now().checked_add(Span::new().seconds(11))?;
    let later = fixture.now.checked_add(Span::new().hours(1))?;
    sqlx::query("DROP TRIGGER reject_process_task ON tasks")
        .execute(fixture.pool())
        .await?;

    let restarted = PgPool::connect_with((*fixture.pool().connect_options()).clone()).await?;
    assert!(!run_one(&restarted, later).await?);
    assert_failed_attempt(
        &fixture,
        1,
        fixture.now,
        Some((earliest, latest)),
        "INTERNAL_ERROR",
    )
    .await?;
    assert_eq!(fixture.branch_result().await?, previous_result);
    fixture.make_retry_due().await?;
    assert!(run_one(&restarted, later).await?);
    let attempts: Vec<(i32, String)> = sqlx::query_as(
        "SELECT a.attempt_number, a.outcome FROM business_process_steps s
         JOIN business_process_step_attempts a ON (a.org_id, a.step_id) = (s.org_id, s.id)
         WHERE s.run_id = $1 AND s.node_id = $2 AND s.state = 'SUCCEEDED' AND s.attempt_count = 2
         ORDER BY a.attempt_number",
    )
    .bind(fixture.run_id)
    .bind(task)
    .fetch_all(fixture.pool())
    .await?;
    assert_eq!(attempts, [(1, "FAILED".into()), (2, "SUCCEEDED".into())]);
    let task_count: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE client_id = $1")
        .bind(fixture.client_id)
        .fetch_one(fixture.pool())
        .await?;
    assert_eq!(task_count, 1);
    let current_node = || {
        sqlx::query_scalar::<_, BusinessProcessNodeId>(
            "SELECT current_node_id FROM business_process_runs WHERE id = $1 AND state = 'READY'",
        )
        .bind(fixture.run_id)
    };
    assert_eq!(
        current_node().fetch_one(fixture.pool()).await?,
        notification
    );
    assert!(run_one(&restarted, later).await?);
    assert_eq!(current_node().fetch_one(fixture.pool()).await?, close);
    assert_eq!(fixture.branch_result().await?, previous_result);
    restarted.close().await;
    Ok(())
}
