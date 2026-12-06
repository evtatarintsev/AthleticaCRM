//! Записи клиентов в группы — аналог `domain/enrollments` (`DbEnrollments`, `AuditEnrollments`, `addToGroups`):
//! добавление и выход из группы с записью в журнал аудита по каждому клиенту.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientId, GroupId};
use i18n::clients::{CLIENT_NOT_FOUND, GROUP_NOT_FOUND};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};

/// Записывает клиентов [client_ids] в группу [group_id] организации [ctx] в момент [now]; уже активный в группе
/// клиент пропускается. Группы нет в организации — `GROUP_NOT_FOUND`, клиента нет в ней — `CLIENT_NOT_FOUND`.
/// Пишет создание `enrollment` в журнал по каждому клиенту.
pub async fn add(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    client_ids: &[ClientId],
    now: Timestamp,
) -> Result<(), AppError> {
    require_group(ctx, tx, group_id).await?;
    for client_id in client_ids {
        require_client(ctx, tx, *client_id).await?;
        sqlx::query(
            "INSERT INTO enrollments (group_id, client_id, enrolled_at)
             VALUES ($1, $2, $3)
             ON CONFLICT (client_id, group_id) WHERE left_at IS NULL DO NOTHING",
        )
        .bind(group_id)
        .bind(client_id)
        .bind(now.to_sqlx())
        .execute(&mut *tx)
        .await
        .on_violation("enrollments_client_id_fkey", || {
            AppError::domain("CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang))
        })?;
    }
    log(ctx, tx, AuditAction::Create, group_id, client_ids).await
}

/// Записывает клиента [client_id] в каждую из групп [group_ids] организации [ctx] — `addToGroups`; ошибка
/// на любой группе откатывает всю транзакцию.
pub async fn add_to_groups(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    group_ids: &[GroupId],
    now: Timestamp,
) -> Result<(), AppError> {
    for group_id in group_ids {
        add(ctx, tx, *group_id, &[client_id], now).await?;
    }
    Ok(())
}

/// Завершает в момент [now] участие клиентов [client_ids] в группе [group_id] организации [ctx]; неактивные
/// пропускаются. Группы нет — `GROUP_NOT_FOUND`. Пишет удаление `enrollment` в журнал по каждому клиенту.
pub async fn remove(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
    client_ids: &[ClientId],
    now: Timestamp,
) -> Result<(), AppError> {
    require_group(ctx, tx, group_id).await?;
    for client_id in client_ids {
        sqlx::query(
            "UPDATE enrollments
             SET left_at = $1
             WHERE group_id = $2 AND client_id = $3 AND left_at IS NULL",
        )
        .bind(now.to_sqlx())
        .bind(group_id)
        .bind(client_id)
        .execute(&mut *tx)
        .await?;
    }
    log(ctx, tx, AuditAction::Delete, group_id, client_ids).await
}

/// `CLIENT_NOT_FOUND`, если клиента [client_id] нет в организации [ctx]: FK на `clients` организацию не видит.
async fn require_client(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<(), AppError> {
    let found: Option<ClientId> =
        sqlx::query_scalar("SELECT id FROM clients WHERE id = $1 AND org_id = $2")
            .bind(client_id)
            .bind(ctx.org_id)
            .fetch_optional(tx)
            .await?;
    athletica_core::ensure!(
        found.is_some(),
        "CLIENT_NOT_FOUND",
        CLIENT_NOT_FOUND.get(ctx.lang)
    );
    Ok(())
}

/// `GROUP_NOT_FOUND`, если группы [group_id] нет в организации [ctx].
async fn require_group(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_id: GroupId,
) -> Result<(), AppError> {
    let found: Option<GroupId> =
        sqlx::query_scalar("SELECT id FROM groups WHERE id = $1 AND org_id = $2")
            .bind(group_id)
            .bind(ctx.org_id)
            .fetch_optional(tx)
            .await?;
    athletica_core::ensure!(
        found.is_some(),
        "GROUP_NOT_FOUND",
        GROUP_NOT_FOUND.get(ctx.lang)
    );
    Ok(())
}

/// Запись [action] `enrollment` по каждому клиенту [client_ids] со снимком `EnrollmentAuditData`.
async fn log(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    action: AuditAction,
    group_id: GroupId,
    client_ids: &[ClientId],
) -> Result<(), AppError> {
    let data = json!({ "groupId": group_id, "clientIds": client_ids });
    for client_id in client_ids {
        audit::log(
            ctx,
            tx,
            action,
            "enrollment",
            *client_id,
            Some(data.clone()),
        )
        .await?;
    }
    Ok(())
}
