//! Ожидание исхода отправки по сохранённому идентификатору письма.

use i18n::business_processes::EMAIL_SEND_FAILED;

use super::{
    AppError, BusinessProcessNodeId, BusinessProcessRunId, BusinessProcessStepId, OrgEmailId,
    OrgId, Postgres, PublishedNode, Timestamp, ToSqlx, Transaction, Value, advance, failure,
    invalid_definition, json, published_node,
};

pub(super) async fn wait(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    run_id: BusinessProcessRunId,
    step_id: BusinessProcessStepId,
    attempt_number: i32,
    email_id: OrgEmailId,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE business_process_steps SET state = 'WAITING_EMAIL', email_id = $3
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(email_id)
    .execute(&mut **tx)
    .await?;
    open_attempt(tx, org_id, step_id, attempt_number, email_id, now).await?;
    sqlx::query(
        "UPDATE business_process_runs
         SET state = 'WAITING_EMAIL', started_at = COALESCE(started_at, $3)
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(run_id)
    .bind(now.to_sqlx())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn open_attempt(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    step_id: BusinessProcessStepId,
    attempt_number: i32,
    email_id: OrgEmailId,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO business_process_step_attempts
            (org_id, step_id, attempt_number, started_at, input_values)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(attempt_number)
    .bind(now.to_sqlx())
    .bind(json!({ "emailId": email_id }))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct DeliveryResult {
    node_id: BusinessProcessNodeId,
    step_id: BusinessProcessStepId,
    attempt_number: i32,
    definition: Value,
    sent: bool,
}

pub(super) async fn observe_one(
    tx: &mut Transaction<'_, Postgres>,
    now: Timestamp,
) -> Result<bool, AppError> {
    let candidate: Option<(OrgId, BusinessProcessRunId)> = sqlx::query_as(
        "SELECT r.org_id, r.id
         FROM business_process_runs r
         WHERE r.state = 'WAITING_EMAIL' AND EXISTS (
             SELECT 1 FROM business_process_steps s
             JOIN org_emails m ON (m.org_id, m.id) = (s.org_id, s.email_id)
             WHERE (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
               AND s.state = 'WAITING_EMAIL' AND m.status IN ('SENT', 'FAILED')
         )
         ORDER BY r.id
         LIMIT 1 FOR UPDATE OF r SKIP LOCKED",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let Some((org_id, run_id)) = candidate else {
        return Ok(false);
    };

    // Ручной повтор мог сменить попытку до захвата запуска. Новый запрос читает её уже под блокировкой.
    let delivery: Option<DeliveryResult> = sqlx::query_as(
        "SELECT s.node_id, s.id AS step_id,
                s.attempt_count AS attempt_number, v.definition, m.status = 'SENT' AS sent
         FROM business_process_runs r
         JOIN business_process_steps s
           ON (s.org_id, s.run_id, s.node_id) = (r.org_id, r.id, r.current_node_id)
         JOIN org_emails m ON (m.org_id, m.id) = (s.org_id, s.email_id)
         JOIN business_process_versions v
           ON (v.org_id, v.process_id, v.id) = (r.org_id, r.process_id, r.version_id)
         WHERE r.org_id = $1 AND r.id = $2 AND r.state = 'WAITING_EMAIL'
           AND s.state = 'WAITING_EMAIL' AND m.status IN ('SENT', 'FAILED')",
    )
    .bind(org_id)
    .bind(run_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(delivery) = delivery else {
        return Ok(false);
    };
    let DeliveryResult {
        node_id,
        step_id,
        attempt_number,
        definition,
        sent,
    } = delivery;
    let next = if sent {
        published_node(definition, node_id)
            .and_then(|node| match node {
                PublishedNode::EmailSend { next, .. } => Ok(next),
                _ => Err(invalid_definition()),
            })
            .map_err(|_| {
                (
                    "BUSINESS_PROCESS_DEFINITION",
                    super::EXECUTION_DEFINITION_INVALID,
                )
            })
    } else {
        Err(("BUSINESS_PROCESS_EMAIL_SEND_FAILED", EMAIL_SEND_FAILED))
    };
    let error = next.as_ref().err().copied();
    sqlx::query(
        "UPDATE business_process_step_attempts
         SET finished_at = $4, outcome = $5, error_code = $6, error_message = $7
         WHERE org_id = $1 AND step_id = $2 AND attempt_number = $3",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(attempt_number)
    .bind(now.to_sqlx())
    .bind(if next.is_ok() { "SUCCEEDED" } else { "FAILED" })
    .bind(error.map(|(code, _)| code))
    .bind(error.map(|(_, explanation)| explanation.ru))
    .execute(&mut **tx)
    .await?;
    match next {
        Ok(next) => advance(tx, org_id, run_id, step_id, Some(next), json!({}), now).await?,
        Err(error) => failure::finish(tx, org_id, run_id, step_id, error, now).await?,
    }
    Ok(true)
}
