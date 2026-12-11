//! Ручное возобновление запуска после окончательного отказа.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessFailureId, BusinessProcessNodeId, BusinessProcessRunId, BusinessProcessStepId,
    OrgEmailId,
};
use i18n::business_processes::EXECUTION_FAILURE_CHANGED;
use i18n::notifications::BUSINESS_PROCESS_RUN_NOT_FOUND;
use jiff::Timestamp;
use serde_json::json;
use sqlx::{Postgres, Transaction};

use crate::audit::{self, AuditAction};
use crate::business_processes::drafts::require_manage;
use crate::mail::outbox;

use super::email;

/// Возвращает в очередь текущий отказ. Вызывающий фиксирует транзакцию после успеха.
pub async fn retry_run(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    run_id: BusinessProcessRunId,
    last_failure_id: BusinessProcessFailureId,
    now: Timestamp,
) -> Result<(), AppError> {
    require_manage(ctx)?;
    // Воркер также захватывает запуск до чтения или изменения текущего шага.
    let (state, node_id): (String, Option<BusinessProcessNodeId>) = sqlx::query_as(
        "SELECT state, current_node_id FROM business_process_runs
         WHERE org_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.org_id)
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::domain(
            "BUSINESS_PROCESS_RUN_NOT_FOUND",
            BUSINESS_PROCESS_RUN_NOT_FOUND.get(ctx.lang),
        )
    })?;
    let failure_changed = || {
        AppError::domain(
            "BUSINESS_PROCESS_FAILURE_CHANGED",
            EXECUTION_FAILURE_CHANGED.get(ctx.lang),
        )
    };
    if state != "FAILED" {
        return Err(failure_changed());
    }

    let (step_id, email_id): (BusinessProcessStepId, Option<OrgEmailId>) = sqlx::query_as(
        "SELECT id, email_id FROM business_process_steps
         WHERE org_id = $1 AND run_id = $2 AND node_id = $3
           AND state = 'FAILED' AND last_failure_id = $4
         FOR UPDATE",
    )
    .bind(ctx.org_id)
    .bind(run_id)
    .bind(node_id)
    .bind(last_failure_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(failure_changed)?;

    if let Some(email_id) = email_id
        && !outbox::retry_failed(tx, ctx.org_id, email_id).await?
    {
        // После подтверждённой отправки повторно проверяем переход, сохраняя исходное письмо.
        let sent: bool = sqlx::query_scalar(
            "SELECT status = 'SENT' FROM org_emails WHERE org_id = $1 AND id = $2",
        )
        .bind(ctx.org_id)
        .bind(email_id)
        .fetch_one(&mut **tx)
        .await?;
        if !sent {
            return Err(failure_changed());
        }
    }
    let observe_email = email_id.is_some();
    let attempt_number: i32 = sqlx::query_scalar(
        "UPDATE business_process_steps
         SET state = CASE WHEN $3 THEN 'WAITING_EMAIL' ELSE 'PENDING' END,
             attempt_count_at_retry = attempt_count,
             attempt_count = attempt_count + CASE WHEN $3 THEN 1 ELSE 0 END,
             last_failure_id = NULL, finished_at = NULL
         WHERE org_id = $1 AND id = $2
         RETURNING attempt_count",
    )
    .bind(ctx.org_id)
    .bind(step_id)
    .bind(observe_email)
    .fetch_one(&mut **tx)
    .await?;
    if let Some(email_id) = email_id {
        email::open_attempt(tx, ctx.org_id, step_id, attempt_number, email_id, now).await?;
    }

    sqlx::query(
        "UPDATE business_process_runs
         SET state = CASE WHEN $3 THEN 'WAITING_EMAIL' ELSE 'READY' END,
             next_attempt_at = DEFAULT, finished_at = NULL
         WHERE org_id = $1 AND id = $2",
    )
    .bind(ctx.org_id)
    .bind(run_id)
    .bind(observe_email)
    .execute(&mut **tx)
    .await?;
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        "business_process_run",
        run_id,
        Some(json!({
            "operation": "retry",
            "stepId": step_id,
            "lastFailureId": last_failure_id,
        })),
    )
    .await
}
