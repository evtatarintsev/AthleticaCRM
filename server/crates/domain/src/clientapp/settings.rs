//! Настройка «Клиентский кабинет включён» — колонка `organizations.client_app_enabled` (`DbClientAppSettings`,
//! `AuditClientAppSettings`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};

/// Включён ли кабинет организации [org_id]; нет организации — выключен.
pub async fn enabled(tx: &mut PgConnection, org_id: OrgId) -> Result<bool, AppError> {
    let enabled: Option<bool> =
        sqlx::query_scalar("SELECT client_app_enabled FROM organizations WHERE id = $1")
            .bind(org_id)
            .fetch_optional(tx)
            .await?;
    Ok(enabled.unwrap_or(false))
}

/// Включает или выключает кабинет организации [ctx] и пишет изменение в аудит (`client_app_settings`, запись —
/// организация, снимок `{"enabled": …}`). Права и условия включения проверяет [`super::admin::set_enabled`].
pub(crate) async fn save(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    enabled: bool,
) -> Result<(), AppError> {
    sqlx::query("UPDATE organizations SET client_app_enabled = $1 WHERE id = $2")
        .bind(enabled)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        "client_app_settings",
        ctx.org_id,
        Some(json!({ "enabled": enabled })),
    )
    .await
}
