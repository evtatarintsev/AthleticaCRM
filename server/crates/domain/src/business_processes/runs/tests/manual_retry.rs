//! Конкурентный ручной повтор, его бюджет, аудит и права доступа.

use super::retries::reject_task;
use super::*;

pub(super) async fn current_failure(
    fixture: &RunFixture,
) -> anyhow::Result<(BusinessProcessStepId, BusinessProcessFailureId)> {
    Ok(sqlx::query_as(
        "SELECT s.id, s.last_failure_id FROM business_process_runs r
         JOIN business_process_steps s
           ON (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
         WHERE r.id = $1 AND r.state = 'FAILED' AND s.state = 'FAILED'",
    )
    .bind(fixture.run_id)
    .fetch_one(fixture.pool())
    .await?)
}

#[tokio::test]
async fn concurrent_manual_retry_starts_one_new_budget_and_preserves_history() -> anyhow::Result<()>
{
    let fixture = RunFixture::new().await?;
    let ctx = &fixture.membership.ctx;
    let pool = fixture.pool();
    assert!(run_one(pool, fixture.now).await?);
    let successful_step = fixture.branch_result().await?;
    let version = || {
        sqlx::query_scalar::<_, BusinessProcessVersionId>(
            "SELECT version_id FROM business_process_runs WHERE id = $1",
        )
        .bind(fixture.run_id)
    };
    let pinned_version = version().fetch_one(pool).await?;
    reject_task(pool, "55P03").await?;

    let mut now = fixture.now;
    for attempt in 0..MAX_ATTEMPTS {
        assert!(run_one(pool, now).await?);
        fixture.make_retry_due().await?;
        now = now.checked_add(retry_delay(attempt))?;
    }
    let (step_id, first_failure) = current_failure(&fixture).await?;
    let mut first = pool.begin().await?;
    retry_run(ctx, &mut first, fixture.run_id, first_failure, now).await?;

    let mut duplicate = pool.begin().await?;
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *duplicate)
        .await?;
    let duplicate_request = retry_run(ctx, &mut duplicate, fixture.run_id, first_failure, now);
    let commit_when_blocked = async {
        timeout(Duration::from_secs(5), async {
            loop {
                let blocked: bool =
                    sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1)) > 0")
                        .bind(pid)
                        .fetch_one(pool)
                        .await?;
                if blocked {
                    return Ok::<_, sqlx::Error>(());
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await??;
        first.commit().await?;
        Ok::<_, anyhow::Error>(())
    };
    let (duplicate_result, commit_result) = tokio::join!(duplicate_request, commit_when_blocked);
    commit_result?;
    assert_eq!(
        duplicate_result.map_err(|error| error.code().to_owned()),
        Err("BUSINESS_PROCESS_FAILURE_CHANGED".into())
    );
    duplicate.rollback().await?;

    for attempt in 0..MAX_ATTEMPTS {
        assert!(run_one(pool, now).await?);
        fixture.make_retry_due().await?;
        now = now.checked_add(retry_delay(attempt))?;
    }
    let (same_step, second_failure) = current_failure(&fixture).await?;
    assert_eq!(step_id, same_step);
    assert_ne!(first_failure, second_failure);

    let mut stale = pool.begin().await?;
    assert_eq!(
        retry_run(ctx, &mut stale, fixture.run_id, first_failure, now)
            .await
            .map_err(|error| error.code().to_owned()),
        Err("BUSINESS_PROCESS_FAILURE_CHANGED".into())
    );
    stale.commit().await?;
    assert!(!run_one(pool, now).await?);
    assert_eq!(current_failure(&fixture).await?, (step_id, second_failure));
    assert_eq!(fixture.branch_result().await?, successful_step);
    assert_eq!(version().fetch_one(pool).await?, pinned_version);

    let attempts: Vec<i32> = sqlx::query_scalar(
        "SELECT attempt_number FROM business_process_step_attempts
         WHERE step_id = $1 AND outcome = 'FAILED' AND error_code = 'INTERNAL_ERROR'
         ORDER BY attempt_number",
    )
    .bind(step_id)
    .fetch_all(pool)
    .await?;
    assert_eq!(attempts, (1..=2 * MAX_ATTEMPTS).collect::<Vec<_>>());
    let notifications: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notifications
         WHERE content->>'kind' = 'business_process_failed' AND content->>'runId' = $1",
    )
    .bind(fixture.run_id.to_string())
    .fetch_one(pool)
    .await?;
    assert_eq!(notifications, 2);
    let audit: Vec<Value> = sqlx::query_scalar(
        "SELECT data FROM audit_logs WHERE entity_type = 'business_process_run'
           AND entity_id = $1 AND org_id = $2 AND user_id = $3 AND action_type = 'update'",
    )
    .bind(fixture.run_id)
    .bind(ctx.org_id)
    .bind(ctx.user_id)
    .fetch_all(pool)
    .await?;
    assert_eq!(
        audit,
        [json!({"operation": "retry", "stepId": step_id, "lastFailureId": first_failure})]
    );
    Ok(())
}

#[tokio::test]
async fn manual_retry_checks_permission_and_organization() -> anyhow::Result<()> {
    let fixture = RunFixture::new().await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    reject_task(fixture.pool(), "23514").await?;
    assert!(run_one(fixture.pool(), fixture.now).await?);
    let failure = current_failure(&fixture).await?;
    let mut denied = fixture.membership.ctx.clone();
    denied.employee.is_owner = false;
    denied.employee.permissions = Default::default();
    let mut foreign = fixture.membership.db.ctx().await?;
    foreign.employee.is_owner = true;
    fixture.membership.db.insert_employee(&foreign).await?;

    for (ctx, code) in [
        (&denied, "PERMISSION_DENIED"),
        (&foreign, "BUSINESS_PROCESS_RUN_NOT_FOUND"),
    ] {
        let mut tx = fixture.pool().begin().await?;
        assert_eq!(
            retry_run(ctx, &mut tx, fixture.run_id, failure.1, fixture.now)
                .await
                .map_err(|error| error.code().to_owned()),
            Err(code.into())
        );
        tx.commit().await?;
    }
    assert_eq!(current_failure(&fixture).await?, failure);
    Ok(())
}
