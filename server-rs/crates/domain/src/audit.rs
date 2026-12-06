//! Журнал аудита — аналог `AuditLog`, `PostgresAuditLog` и `logCreate`/`logUpdate`/`logDelete`.
//!
//! Агрегат пишет запись сам, в той же транзакции, что и изменение (в Kotlin — декораторы `AuditXxx`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Действие над сущностью — значения `AuditActionType`, которые пишут агрегаты.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    /// Создание.
    Create,
    /// Изменение (Kotlin пишет его и при первом сохранении справочников).
    Update,
    /// Удаление.
    Delete,
}

impl AuditAction {
    /// Значение колонки `action_type`.
    fn code(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }
}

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
