//! Блокировка активного назначения при переключении версии и записи события.

use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessVersionId, OrgId};
use sqlx::{Postgres, Transaction};

use super::{EventType, drafts::event_key};

/// Возвращает назначенную версию для [event], удерживая совместную блокировку до фиксации [tx].
pub async fn lock_for_event(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    event: EventType,
) -> Result<Option<BusinessProcessVersionId>, AppError> {
    let event = event_key(event);
    ensure_binding(tx, org_id, event).await?;
    Ok(sqlx::query_scalar(
        "SELECT active_version_id FROM business_process_bindings
         WHERE org_id = $1 AND event_type = $2 FOR SHARE",
    )
    .bind(org_id)
    .bind(event)
    .fetch_one(&mut **tx)
    .await?)
}

/// Блокирует назначение на изменение и возвращает его активную версию и ревизию.
pub(super) async fn lock_for_change(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    event: &str,
) -> Result<(Option<BusinessProcessVersionId>, i64), AppError> {
    ensure_binding(tx, org_id, event).await?;
    Ok(sqlx::query_as(
        "SELECT active_version_id, revision FROM business_process_bindings
         WHERE org_id = $1 AND event_type = $2 FOR UPDATE",
    )
    .bind(org_id)
    .bind(event)
    .fetch_one(&mut **tx)
    .await?)
}

/// Создаёт строку назначения для первого обращения, чтобы и оно участвовало в блокировке.
async fn ensure_binding(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    event: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO business_process_bindings (org_id, event_type) VALUES ($1, $2)
         ON CONFLICT (org_id, event_type) DO NOTHING",
    )
    .bind(org_id)
    .bind(event)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
