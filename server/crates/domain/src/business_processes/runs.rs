//! Транзакционное исполнение очереди запусков.

use athletica_core::auth::{Actor, SystemCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessNodeId, BusinessProcessRunId, BusinessProcessStepId, MembershipId, OrgEmailId,
    OrgId, TaskId,
};
use athletica_core::lang::Lang;
use i18n::business_processes::{EXECUTION_DEFINITION_INVALID, EXECUTION_SOURCE_EVENT_INVALID};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{Acquire, PgConnection, PgPool, Postgres, Transaction};

use crate::events::outbox::{MAX_ATTEMPTS, retry_delay};
use crate::notifications::{self, NotificationContent};
use crate::{org, tasks};

use super::PublishedDefinition;
use super::context::MembershipContext;
use super::evaluation::evaluate;
use super::nodes::PublishedNode;
use super::preparation::{
    enqueue_email, prepare_task, render_text, resolve_notification_recipient,
};

mod email;
mod failure;
mod retry;

pub use retry::retry_run;

#[derive(sqlx::FromRow)]
struct ReadyRun {
    id: BusinessProcessRunId,
    org_id: OrgId,
    current_node_id: Option<BusinessProcessNodeId>,
    definition: Value,
    payload: Value,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum SourceEvent {
    #[serde(rename_all = "camelCase")]
    MembershipExpired { membership_id: MembershipId },
}

struct LocalSuccess {
    next: Option<BusinessProcessNodeId>,
    input: Value,
    result: Value,
}

enum StepSuccess {
    Local(LocalSuccess),
    WaitingEmail(OrgEmailId),
}

/// Выполняет один готовый шаг или обрабатывает подтверждённую отправку либо отказ SMTP.
/// При ошибке фиксации следующий вызов снова читает сохранённое состояние очереди.
pub async fn run_one(pool: &PgPool, now: Timestamp) -> Result<bool, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "SELECT set_config('statement_timeout', '5s', true),
                set_config('transaction_timeout', '30s', true)",
    )
    .execute(&mut *tx)
    .await?;
    let worked = email::observe_one(&mut tx, now).await? || execute_one(&mut tx, now).await?;
    tx.commit().await?;
    Ok(worked)
}

async fn execute_one(tx: &mut Transaction<'_, Postgres>, now: Timestamp) -> Result<bool, AppError> {
    let run: Option<ReadyRun> = sqlx::query_as(
        "SELECT r.id, r.org_id, r.current_node_id, v.definition, e.payload
         FROM business_process_runs r
         JOIN business_process_versions v
           ON (v.org_id, v.process_id, v.id) = (r.org_id, r.process_id, r.version_id)
         JOIN domain_events e ON (e.org_id, e.id) = (r.org_id, r.source_event_id)
         WHERE r.state = 'READY' AND r.next_attempt_at <= statement_timestamp()
         ORDER BY r.next_attempt_at, r.id
         LIMIT 1 FOR UPDATE OF r SKIP LOCKED",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some(run) = run else {
        return Ok(false);
    };
    let org_id = run.org_id;
    let run_id = run.id;
    let invalid_run = ("BUSINESS_PROCESS_DEFINITION", EXECUTION_DEFINITION_INVALID);
    let Some(node_id) = run.current_node_id else {
        failure::finish_run(tx, org_id, run_id, invalid_run, now).await?;
        return Ok(true);
    };
    let attempt: Option<(BusinessProcessStepId, i32, i32)> = sqlx::query_as(
        "INSERT INTO business_process_steps (org_id, run_id, node_id, state, attempt_count, started_at)
         VALUES ($1, $2, $3, 'PENDING', 1, $4)
         ON CONFLICT (org_id, run_id, node_id)
         DO UPDATE SET attempt_count = business_process_steps.attempt_count + 1
         WHERE business_process_steps.state = 'PENDING'
         RETURNING id, attempt_count, attempt_count - attempt_count_at_retry",
    )
    .bind(run.org_id)
    .bind(run.id)
    .bind(node_id)
    .bind(now.to_sqlx())
    .fetch_optional(&mut **tx)
    .await?;
    let Some((step_id, attempt_number, cycle_attempt)) = attempt else {
        // Сохраняем историю уже завершённого шага, на который ошибочно указывает запуск.
        failure::finish_run(tx, org_id, run_id, invalid_run, now).await?;
        return Ok(true);
    };

    let mut step = tx.begin().await?;
    let success = match execute_step(&mut step, run, step_id, node_id, now).await {
        Ok(StepSuccess::Local(success)) => {
            step.commit().await?;
            success
        }
        Ok(StepSuccess::WaitingEmail(email_id)) => {
            step.commit().await?;
            email::wait(tx, org_id, run_id, step_id, attempt_number, email_id, now).await?;
            return Ok(true);
        }
        Err(error) => {
            step.rollback().await?;
            let public_error = failure::public_error(&error);
            if !matches!(&error, AppError::Domain { .. }) || public_error.0 != error.code() {
                tracing::warn!(%run_id, %step_id, attempt_number, ?error, "Ошибка локального шага бизнес-процесса");
            }
            sqlx::query(
                "INSERT INTO business_process_step_attempts
                    (org_id, step_id, attempt_number, started_at, finished_at, outcome, error_code, error_message)
                 VALUES ($1, $2, $3, $4, $4, 'FAILED', $5, $6)",
            )
            .bind(org_id)
            .bind(step_id)
            .bind(attempt_number)
            .bind(now.to_sqlx())
            .bind(public_error.0)
            .bind(public_error.1.ru)
            .execute(&mut **tx)
            .await?;
            if cycle_attempt < MAX_ATTEMPTS && is_transient(&error) {
                sqlx::query(
                    "UPDATE business_process_runs
                     SET next_attempt_at = statement_timestamp() + make_interval(secs => $3),
                         started_at = COALESCE(started_at, $4)
                     WHERE org_id = $1 AND id = $2",
                )
                .bind(org_id)
                .bind(run_id)
                .bind(retry_delay(cycle_attempt - 1).as_secs_f64())
                .bind(now.to_sqlx())
                .execute(&mut **tx)
                .await?;
                return Ok(true);
            }
            failure::finish(tx, org_id, run_id, step_id, public_error, now).await?;
            return Ok(true);
        }
    };
    sqlx::query(
        "INSERT INTO business_process_step_attempts
            (org_id, step_id, attempt_number, started_at, finished_at, outcome, input_values)
         VALUES ($1, $2, $3, $4, $4, 'SUCCEEDED', $5)",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(attempt_number)
    .bind(now.to_sqlx())
    .bind(success.input)
    .execute(&mut **tx)
    .await?;
    advance(
        tx,
        org_id,
        run_id,
        step_id,
        success.next,
        success.result,
        now,
    )
    .await?;
    Ok(true)
}

async fn advance(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    run_id: BusinessProcessRunId,
    step_id: BusinessProcessStepId,
    next: Option<BusinessProcessNodeId>,
    result: Value,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE business_process_steps SET state = 'SUCCEEDED', result = $3, finished_at = $4
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(result)
    .bind(now.to_sqlx())
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE business_process_runs
         SET current_node_id = $3, next_attempt_at = DEFAULT, started_at = COALESCE(started_at, $4),
             state = CASE WHEN $3 IS NULL THEN 'SUCCEEDED' ELSE 'READY' END,
             finished_at = CASE WHEN $3 IS NULL THEN $4 END
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(run_id)
    .bind(next)
    .bind(now.to_sqlx())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Повторяем только технические ошибки, которые могут исчезнуть без изменения данных или кода.
fn is_transient(error: &AppError) -> bool {
    let AppError::Internal(error) = error else {
        return false;
    };
    match error.downcast_ref::<sqlx::Error>() {
        Some(sqlx::Error::Database(error)) => error.code().is_some_and(|code| {
            code.starts_with("08")
                || code.starts_with("53")
                || matches!(
                    code.as_ref(),
                    "40001" | "40P01" | "55P03" | "57014" | "57P01" | "57P02" | "57P03"
                )
        }),
        Some(sqlx::Error::Io(_) | sqlx::Error::Tls(_) | sqlx::Error::PoolTimedOut) => true,
        _ => false,
    }
}

/// Читает закреплённое определение и выполняет узел внутри точки сохранения.
async fn execute_step(
    tx: &mut PgConnection,
    run: ReadyRun,
    step_id: BusinessProcessStepId,
    node_id: BusinessProcessNodeId,
    now: Timestamp,
) -> Result<StepSuccess, AppError> {
    let node = published_node(run.definition, node_id)?;
    let SourceEvent::MembershipExpired { membership_id } = serde_json::from_value(run.payload)
        .map_err(|_| {
            AppError::domain(
                "BUSINESS_PROCESS_SOURCE_EVENT",
                EXECUTION_SOURCE_EVENT_INVALID.get(Lang::Ru),
            )
        })?;
    let next = match &node {
        PublishedNode::Start { next, .. } => Some(*next),
        PublishedNode::End { .. } => None,
        _ => {
            let system = org::system_ctx(tx, run.org_id).await?;
            return execute_local(tx, &system, step_id, membership_id, &node, now).await;
        }
    };
    Ok(StepSuccess::Local(LocalSuccess {
        next,
        input: json!({}),
        result: json!({}),
    }))
}

async fn execute_local(
    tx: &mut PgConnection,
    system: &SystemCtx,
    step_id: BusinessProcessStepId,
    membership_id: MembershipId,
    node: &PublishedNode,
    now: Timestamp,
) -> Result<StepSuccess, AppError> {
    let actor = Actor::System(system);
    let today = org::today_of(actor, tx, now).await?;
    let context = MembershipContext::load(actor, tx, membership_id, today).await?;
    let (next, input, result) = match node {
        PublishedNode::Condition {
            condition,
            on_true,
            on_false,
            ..
        } => {
            let matched = evaluate(&context, condition)?;
            let next = if matched { *on_true } else { *on_false };
            (
                next,
                json!({ "membershipId": membership_id }),
                json!({ "matched": matched, "nextNodeId": next }),
            )
        }
        PublishedNode::MembershipClose { next, .. } => {
            context
                .membership
                .close_by_business_process(system, tx, step_id, today)
                .await?;
            (
                *next,
                json!({ "membershipId": membership_id }),
                json!({ "membershipId": membership_id }),
            )
        }
        PublishedNode::MembershipExtend {
            next, days, reason, ..
        } => {
            let reason = render_text(&context, reason);
            let membership = context
                .membership
                .extend_by_business_process(system, tx, step_id, *days, &reason, today)
                .await?;
            (
                *next,
                json!({ "membershipId": membership_id, "days": days, "reason": reason }),
                json!({ "membershipId": membership_id, "endDate": membership.end_date }),
            )
        }
        PublishedNode::TaskCreate {
            next,
            title,
            description,
            due_in_days,
            assignee,
            ..
        } => {
            let fields =
                prepare_task(&context, tx, title, description, *due_in_days, *assignee).await?;
            let input = json!({
                "clientId": fields.client_id,
                "title": fields.title,
                "description": fields.description,
                "dueInDays": fields.due_in_days,
                "assigneeId": fields.assignee_id,
            });
            let task = tasks::create_by_system(actor, tx, TaskId::generate(), fields, now).await?;
            (*next, input, json!({ "taskId": task.id() }))
        }
        PublishedNode::NotificationSend {
            next,
            recipient,
            title,
            text,
            ..
        } => {
            let employee_id = resolve_notification_recipient(&context, tx, *recipient).await?;
            let title = render_text(&context, title);
            let body = render_text(&context, text);
            let input = json!({ "employeeId": employee_id, "title": title, "body": body });
            let content = NotificationContent::BusinessProcessMessage { title, body };
            let id = notifications::send(actor, tx, &content, &[employee_id], now).await?;
            (*next, input, json!({ "notificationId": id }))
        }
        PublishedNode::EmailSend {
            recipient,
            subject,
            text,
            ..
        } => {
            let email_id = enqueue_email(&context, tx, *recipient, subject, text).await?;
            return Ok(StepSuccess::WaitingEmail(email_id));
        }
        _ => return Err(invalid_definition()),
    };
    Ok(StepSuccess::Local(LocalSuccess {
        next: Some(next),
        input,
        result,
    }))
}

fn published_node(
    definition: Value,
    node_id: BusinessProcessNodeId,
) -> Result<PublishedNode, AppError> {
    let definition: PublishedDefinition =
        serde_json::from_value(definition).map_err(|_| invalid_definition())?;
    definition
        .nodes
        .into_iter()
        .find(|node| node.id() == node_id)
        .ok_or_else(invalid_definition)
}

fn invalid_definition() -> AppError {
    AppError::domain(
        "BUSINESS_PROCESS_DEFINITION",
        EXECUTION_DEFINITION_INVALID.get(Lang::Ru),
    )
}

#[cfg(test)]
mod tests;
