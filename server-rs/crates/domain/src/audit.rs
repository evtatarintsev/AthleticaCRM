//! Журнал аудита — аналог `AuditLog`, `PostgresAuditLog` и `logCreate`/`logUpdate`/`logDelete`.
//!
//! Агрегат пишет запись сам, в той же транзакции, что и изменение (в Kotlin — декораторы `AuditXxx`).

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Действие над сущностью — тип записи журнала (`AuditActionType`).
pub use athletica_core::audit::AuditActionType as AuditAction;

/// Записывает действие [action] сотрудника [ctx] над сущностью типа [entity_type] с идентификатором
/// [entity_id]; [data] — JSON-снимок сущности, `None` — без снимка.
pub async fn log(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    action: AuditAction,
    entity_type: &str,
    entity_id: impl Into<Uuid>,
    data: Option<Value>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO audit_logs (org_id, user_id, username, action_type, entity_type, entity_id, data, ip_address)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(ctx.org_id)
    .bind(ctx.user_id)
    .bind(&ctx.username)
    .bind(action.code())
    .bind(entity_type)
    .bind(entity_id.into())
    .bind(data.map(Json))
    .bind(&ctx.client_ip)
    .execute(tx)
    .await?;
    Ok(())
}

/// Записывает действие [action] сотрудника [ctx] без сущности и снимка — `AuditEvent(ctx, actionType)`.
pub async fn log_action(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    action: AuditAction,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO audit_logs (org_id, user_id, username, action_type, ip_address)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(ctx.org_id)
    .bind(ctx.user_id)
    .bind(&ctx.username)
    .bind(action.code())
    .bind(&ctx.client_ip)
    .execute(tx)
    .await?;
    Ok(())
}

/// Записывает действие [action] над сущностью от имени [actor]: сотрудника — как [`log`], системы — автором
/// «Система» (`AuditSystemActor` на русском) без пользователя и адреса, как декораторы `AuditXxx` Kotlin.
pub async fn log_by(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    action: AuditAction,
    entity_type: &str,
    entity_id: impl Into<Uuid>,
    data: Option<Value>,
) -> Result<(), AppError> {
    let ctx = match actor {
        Actor::Employee(ctx) => return log(ctx, tx, action, entity_type, entity_id, data).await,
        Actor::System(ctx) => ctx,
    };
    sqlx::query(
        "INSERT INTO audit_logs (org_id, username, action_type, entity_type, entity_id, data)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(ctx.org_id)
    .bind(i18n::memberships::AUDIT_SYSTEM_ACTOR.get(actor.lang()))
    .bind(action.code())
    .bind(entity_type)
    .bind(entity_id.into())
    .bind(data.map(Json))
    .execute(tx)
    .await?;
    Ok(())
}
