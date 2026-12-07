//! Управление клиентским кабинетом из CRM — аналог `usecases/clientapp/ClientAppAdmin`: включение, приглашения,
//! напоминания и отключение доступов.
//!
//! Уведомление о приглашении уходит первым включённым каналом организации, который пишет на номер телефона,
//! системным сообщением в переписке клиента; нет такого канала — приглашение всё равно действует, а ответ сообщает,
//! что уведомление не ушло. Изменения доступов пишутся в аудит (`client_app_access`).

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::ContactType;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, GroupId, OrgId};
use athletica_core::money::{Currency, Money};
use athletica_core::permissions::UserPermission;
use i18n::clientapp::{
    CLIENT_APP_BALANCE_BELOW_THRESHOLD, CLIENT_APP_CURRENCY_UNSUPPORTED, CLIENT_APP_DISABLED,
    CLIENT_APP_MANAGE_DENIED, CLIENT_APP_PHONE_ACTION_UNAVAILABLE, client_app_invitation,
};
use jiff::Timestamp;
use serde_json::json;
use sqlx::PgConnection;

use super::{AccessRecord, ClientAppAccess, settings};
use crate::audit::{self, AuditAction};
use crate::channels::{self, ChannelIntegration};
use crate::client_contacts::PhoneDigits;
use crate::conversations::{self, Author};
use crate::deliveries;

/// Настройки кабинета из `clientApp` в `application.conf` (`ClientAppConfig` и `VerificationPrices` Kotlin).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientAppConfig {
    /// Адрес кабинета для ссылок в приглашениях (`CABINET_PUBLIC_URL`).
    pub public_url: String,
    /// Порог долга (`CLIENT_APP_DEBT_THRESHOLD`, рубли, больше нуля): организация с балансом не выше минус порога
    /// не оплачивает вход своих клиентов.
    pub debt_threshold: Money,
    /// Текущая версия условий использования и политики обработки ПД; смена требует принять их заново.
    pub terms_version: String,
    /// Цена кода в Telegram с наценкой (рубли, не меньше нуля).
    pub telegram_price: Money,
    /// Цена подтверждённого звонка с наценкой (рубли, не меньше нуля).
    pub call_price: Money,
}

/// Итог массового приглашения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkInvite {
    /// Сколько клиентов приглашено.
    pub invited: i32,
    /// Ушли ли уведомления.
    pub notified: bool,
}

/// Нет права `CAN_MANAGE_CLIENT_APP` — `PERMISSION_DENIED` (`requireManageClientApp`).
pub fn require_manage(ctx: &EmployeeCtx) -> Result<(), AppError> {
    athletica_core::ensure!(
        ctx.has_permission(UserPermission::CanManageClientApp),
        "PERMISSION_DENIED",
        CLIENT_APP_MANAGE_DENIED.get(ctx.lang)
    );
    Ok(())
}

/// Выше ли баланс организации [org_id] минус порога [threshold] (`VerificationBilling.solvent`): только тогда её
/// клиенты могут входить в кабинет. Баланс — сумма журнала: `balance_after` последней строки бывает неверен у
/// записей, сделанных до блокировки журнала.
pub async fn solvent(
    tx: &mut PgConnection,
    org_id: OrgId,
    threshold: Money,
) -> Result<bool, AppError> {
    let solvent: Option<bool> = sqlx::query_scalar(
        "SELECT COALESCE((SELECT SUM(j.amount) FROM org_balance_journal j WHERE j.org_id = $1), 0) > -$2",
    )
    .bind(org_id)
    .bind(threshold.to_db())
    .fetch_one(tx)
    .await?;
    Ok(solvent.unwrap_or(false))
}

/// Не могут ли клиенты организации [ctx] войти в кабинет из-за долга: баланс не выше минус порога [config].
pub async fn login_suspended(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
) -> Result<bool, AppError> {
    Ok(!solvent(tx, ctx.org_id, config.debt_threshold).await?)
}

/// Включает или выключает кабинет; нужно право `CAN_MANAGE_CLIENT_APP`. Включить можно только организации в рублях
/// (`CLIENT_APP_CURRENCY_UNSUPPORTED`) с балансом выше минус порога долга (`CLIENT_APP_BALANCE_BELOW_THRESHOLD`).
pub async fn set_enabled(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    enabled: bool,
) -> Result<(), AppError> {
    require_manage(ctx)?;
    if enabled {
        athletica_core::ensure!(
            ctx.currency == Currency::Rub,
            "CLIENT_APP_CURRENCY_UNSUPPORTED",
            CLIENT_APP_CURRENCY_UNSUPPORTED.get(ctx.lang)
        );
        athletica_core::ensure!(
            !login_suspended(ctx, tx, config).await?,
            "CLIENT_APP_BALANCE_BELOW_THRESHOLD",
            CLIENT_APP_BALANCE_BELOW_THRESHOLD.get(ctx.lang)
        );
    }
    settings::save(ctx, tx, enabled).await
}

/// Приглашает клиента [client_id] в момент [now]: его номера в статусе «не приглашён», «это не я» и «отключён»
/// становятся приглашёнными, на них уходит уведомление. Возвращает, ушло ли уведомление. Кабинет выключен —
/// `CLIENT_APP_DISABLED`.
pub async fn invite(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    client_id: ClientId,
    now: Timestamp,
) -> Result<bool, AppError> {
    ensure_enabled(ctx, tx).await?;
    let channel = phone_channel(ctx, tx).await?;
    let phones = super::by_client(ctx, tx, client_id).await?;
    invite_phones(ctx, tx, config, client_id, phones, channel.as_ref(), now).await?;
    Ok(channel.is_some())
}

/// Приглашает в момент [now] активных клиентов организации ([group_ids] `None`) или участников групп [group_ids]:
/// только номера в статусе «не приглашён», поэтому повторный запуск не шлёт уведомлений уже приглашённым, а номера
/// «это не я» и «отключён» не трогает. Нужно право `CAN_MANAGE_CLIENT_APP`.
pub async fn bulk_invite(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    group_ids: Option<&[GroupId]>,
    now: Timestamp,
) -> Result<BulkInvite, AppError> {
    require_manage(ctx)?;
    ensure_enabled(ctx, tx).await?;
    let channel = phone_channel(ctx, tx).await?;
    let mut by_client: Vec<(ClientId, Vec<ClientAppAccess>)> = Vec::new();
    for access in super::not_invited(ctx, tx, group_ids).await? {
        let client_id = access.client_id;
        let access = ClientAppAccess::NotInvited(access);
        match by_client.iter_mut().find(|(id, _)| *id == client_id) {
            Some((_, phones)) => phones.push(access),
            None => by_client.push((client_id, vec![access])),
        }
    }
    let invited = i32::try_from(by_client.len()).unwrap_or(i32::MAX);
    for (client_id, phones) in by_client {
        invite_phones(ctx, tx, config, client_id, phones, channel.as_ref(), now).await?;
    }
    Ok(BulkInvite {
        invited,
        notified: channel.is_some(),
    })
}

/// «Напомнить» в момент [now]: повторно уведомляет приглашённый номер [phone] клиента [client_id] — не чаще раза в
/// сутки (`CLIENT_APP_REMIND_TOO_SOON`). Возвращает, ушло ли уведомление. Кабинет выключен — `CLIENT_APP_DISABLED`.
pub async fn remind(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    client_id: ClientId,
    phone: &PhoneDigits,
    now: Timestamp,
) -> Result<bool, AppError> {
    ensure_enabled(ctx, tx).await?;
    let ClientAppAccess::Invited(access) = access(ctx, tx, client_id, phone).await? else {
        return Err(action_unavailable(ctx));
    };
    let channel = phone_channel(ctx, tx).await?;
    let reminded = access
        .remind(tx, channel.as_ref().map(|it| it.name.as_str()), now)
        .await?;
    logged(
        ctx,
        tx,
        &ClientAppAccess::Invited(reminded),
        channel.as_ref(),
    )
    .await?;
    if let Some(channel) = &channel {
        notify(
            ctx,
            tx,
            config,
            client_id,
            std::slice::from_ref(phone),
            channel,
            now,
        )
        .await?;
    }
    Ok(channel.is_some())
}

/// «Отключить» в момент [now]: доступ номера [phone] клиента [client_id] в статусе «приглашён» или «подключён»
/// становится отключённым. Сеансы аккаунта номера и его доступы в других организациях не меняются.
pub async fn disable(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    phone: &PhoneDigits,
    now: Timestamp,
) -> Result<(), AppError> {
    let disabled = match access(ctx, tx, client_id, phone).await? {
        ClientAppAccess::Invited(it) => it.disable(tx, now).await?,
        ClientAppAccess::Connected(it) => it.disable(tx, now).await?,
        _ => return Err(action_unavailable(ctx)),
    };
    logged(ctx, tx, &ClientAppAccess::Disabled(disabled), None).await
}

/// Переводит в «приглашён» в момент [now] подходящие доступы [phones] клиента [client_id] и шлёт им одно
/// уведомление каналом [channel].
async fn invite_phones(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    client_id: ClientId,
    phones: Vec<ClientAppAccess>,
    channel: Option<&ChannelIntegration>,
    now: Timestamp,
) -> Result<(), AppError> {
    let name = channel.map(|it| it.name.as_str());
    let mut invited = Vec::new();
    for access in phones {
        let done = match access {
            ClientAppAccess::NotInvited(it) => it.invite(tx, name, now).await?,
            ClientAppAccess::NotMe(it) => it.invite(tx, name, now).await?,
            ClientAppAccess::Disabled(it) => it.invite(tx, name, now).await?,
            ClientAppAccess::Invited(_) | ClientAppAccess::Connected(_) => continue,
        };
        invited.push(ClientAppAccess::Invited(done));
    }
    for access in &invited {
        logged(ctx, tx, access, channel).await?;
    }
    if let Some(channel) = channel
        && !invited.is_empty()
    {
        let phones: Vec<PhoneDigits> = invited.iter().map(|it| it.phone().clone()).collect();
        notify(ctx, tx, config, client_id, &phones, channel, now).await?;
    }
    Ok(())
}

/// Уведомление о приглашении клиента [client_id] на номера [phones] каналом [channel] в момент [now]: одно
/// системное сообщение в переписке клиента и доставка на каждый номер. Текст — название организации и ссылка, без
/// данных клиента.
async fn notify(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    config: &ClientAppConfig,
    client_id: ClientId,
    phones: &[PhoneDigits],
    channel: &ChannelIntegration,
    now: Timestamp,
) -> Result<(), AppError> {
    let org = crate::org::current(ctx, tx).await?;
    let body = client_app_invitation(ctx.lang, org.name(), &config.public_url);
    let actor = Actor::Employee(ctx);
    let conversation = conversations::for_client(actor, tx, client_id).await?;
    let message = conversation
        .append_outbound(actor, tx, Author::System, &body, now)
        .await?;
    for phone in phones {
        let enabled = deliveries::enabled_channel(ctx, tx, channel.id).await?;
        deliveries::create(
            ctx,
            tx,
            message,
            enabled,
            &format!("+{}", phone.as_str()),
            now,
        )
        .await?;
    }
    conversation.touch(actor, tx).await
}

/// Записывает новый статус доступа [access] в аудит; [channel] — канал уведомления, если оно ушло.
async fn logged(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    access: &ClientAppAccess,
    channel: Option<&ChannelIntegration>,
) -> Result<(), AppError> {
    let Some(AccessRecord { id, phone, .. }) = access.record() else {
        return Ok(());
    };
    let mut data = json!({ "status": access.status(), "phone": phone.as_str() });
    if let Some(channel) = channel {
        data["notifiedVia"] = json!(channel.id);
    }
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        "client_app_access",
        *id,
        Some(data),
    )
    .await
}

/// Доступ номера [phone] клиента [client_id]; номера у клиента нет — «действие недоступно».
async fn access(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    phone: &PhoneDigits,
) -> Result<ClientAppAccess, AppError> {
    super::by_client(ctx, tx, client_id)
        .await?
        .into_iter()
        .find(|it| it.phone() == phone)
        .ok_or_else(|| action_unavailable(ctx))
}

/// Первый включённый канал организации, который пишет на номер телефона; `None` — такого нет.
async fn phone_channel(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
) -> Result<Option<ChannelIntegration>, AppError> {
    Ok(channels::enabled_for(ctx, tx, ContactType::Phone)
        .await?
        .into_iter()
        .next())
}

/// Кабинет выключен — `CLIENT_APP_DISABLED`.
async fn ensure_enabled(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    athletica_core::ensure!(
        settings::enabled(tx, ctx.org_id).await?,
        "CLIENT_APP_DISABLED",
        CLIENT_APP_DISABLED.get(ctx.lang)
    );
    Ok(())
}

/// Действие недоступно для номера: его нет у клиента или статус не тот (`CLIENT_APP_ACCESS_CHANGED`).
fn action_unavailable(ctx: &EmployeeCtx) -> AppError {
    AppError::domain(
        "CLIENT_APP_ACCESS_CHANGED",
        CLIENT_APP_PHONE_ACTION_UNAVAILABLE.get(ctx.lang),
    )
}
