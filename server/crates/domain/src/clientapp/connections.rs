//! Ответ аккаунта кабинета на приглашение организации — «Подключить» или «Это не я» (`ClientAppConnections`), и
//! удаление аккаунта самим человеком (`ClientAppAccountDeletion`).
//!
//! Аккаунт и его сеансы — таблицы входа в кабинет (`domain/clientapp/auth`, задача 13.2); отсюда нужен только номер
//! действующего аккаунта, завершение всех его сеансов и обезличивание.

use athletica_core::auth::{Actor, ClientAccountCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccountId, OrgId, TaskId};
use athletica_core::values::NonBlankName;
use i18n::Lang;
use i18n::clientapp::{
    CLIENT_APP_INVITATION_NOT_FOUND, CLIENT_APP_NOT_ME_TASK_TITLE,
    client_app_not_me_task_description,
};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use super::{ClientAppAccess, InvitedAccess};
use crate::client_contacts::PhoneDigits;
use crate::tasks::{self, TaskFields};

/// Подключает аккаунт [ctx] к организации [org_id] в момент [now]: все приглашённые доступы его номера в ней
/// становятся подключёнными. Нет приглашения — `CLIENT_APP_INVITATION_NOT_FOUND`.
pub async fn connect(
    ctx: &ClientAccountCtx,
    tx: &mut PgConnection,
    org_id: OrgId,
    now: Timestamp,
) -> Result<(), AppError> {
    for access in invited(ctx, tx, org_id).await? {
        access.connect(tx, now).await?;
    }
    Ok(())
}

/// «Это не я» в момент [now]: приглашённые доступы номера аккаунта [ctx] в организации [org_id] получают статус
/// «это не я», и по каждому клиенту организации система создаёт задачу «Проверьте номер телефона» — не больше одной
/// открытой на доступ. Нет приглашения — `CLIENT_APP_INVITATION_NOT_FOUND`.
pub async fn not_me(
    ctx: &ClientAccountCtx,
    tx: &mut PgConnection,
    org_id: OrgId,
    now: Timestamp,
) -> Result<(), AppError> {
    let invited = invited(ctx, tx, org_id).await?;
    let system = crate::org::system_ctx(tx, org_id).await?;
    for access in invited {
        let rejected = access.reject_as_not_me(tx, now).await?;
        let task_id = TaskId::generate();
        if super::reserve_not_me_task(tx, &rejected, task_id).await? {
            let record = rejected.record();
            let fields = TaskFields {
                title: NonBlankName::try_from(CLIENT_APP_NOT_ME_TASK_TITLE.ru.to_owned())?,
                description: client_app_not_me_task_description(Lang::Ru, record.phone.as_str()),
                client_id: Some(record.client_id),
                due_date: None,
                due_date_end: None,
            };
            tasks::create(Actor::System(&system), tx, task_id, fields, now).await?;
        }
    }
    Ok(())
}

/// Удаляет аккаунт [ctx] в момент [now] (отзыв согласия): приглашённые и подключённые доступы его номера во всех
/// организациях становятся отключёнными, все сеансы аккаунта завершаются, номер обезличивается — следующий вход с
/// тем же номером создаёт новый аккаунт. Доступы «это не я» и уже отключённые не меняются: данных они и так не дают.
/// Данные учёта остаются у организаций. Аккаунта уже нет — [`AppError::SessionRevoked`].
pub async fn delete_account(
    ctx: &ClientAccountCtx,
    tx: &mut PgConnection,
    now: Timestamp,
) -> Result<(), AppError> {
    let phone = account_phone(tx, ctx.account_id).await?;
    for access in super::all_by_phone(tx, &phone).await? {
        match access {
            ClientAppAccess::Invited(it) => {
                it.disable(tx, now).await?;
            }
            ClientAppAccess::Connected(it) => {
                it.disable(tx, now).await?;
            }
            _ => {}
        }
    }
    sqlx::query("DELETE FROM client_app_sessions WHERE account_id = $1")
        .bind(ctx.account_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "UPDATE client_app_accounts SET phone_digits = NULL, deleted_at = $1 WHERE id = $2 AND deleted_at IS NULL",
    )
    .bind(now.to_sqlx())
    .bind(ctx.account_id)
    .execute(tx)
    .await?;
    Ok(())
}

/// Приглашённые доступы номера аккаунта [ctx] в организации [org_id]; пусто — `CLIENT_APP_INVITATION_NOT_FOUND`.
async fn invited(
    ctx: &ClientAccountCtx,
    tx: &mut PgConnection,
    org_id: OrgId,
) -> Result<Vec<InvitedAccess>, AppError> {
    let phone = account_phone(tx, ctx.account_id).await?;
    let invited: Vec<InvitedAccess> = super::by_phone(tx, &phone)
        .await?
        .into_iter()
        .filter_map(|it| match it {
            ClientAppAccess::Invited(access) if access.record().org_id == org_id => Some(access),
            _ => None,
        })
        .collect();
    athletica_core::ensure!(
        !invited.is_empty(),
        "CLIENT_APP_INVITATION_NOT_FOUND",
        CLIENT_APP_INVITATION_NOT_FOUND.get(ctx.lang)
    );
    Ok(invited)
}

/// Номер действующего аккаунта [account_id]; аккаунт удалён — [`AppError::SessionRevoked`].
async fn account_phone(
    tx: &mut PgConnection,
    account_id: ClientAppAccountId,
) -> Result<PhoneDigits, AppError> {
    let digits: Option<String> = sqlx::query_scalar(
        "SELECT phone_digits FROM client_app_accounts WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(account_id)
    .fetch_optional(tx)
    .await?;
    digits
        .as_deref()
        .and_then(PhoneDigits::from)
        .ok_or(AppError::SessionRevoked)
}
