//! Кабинет клиента — аналог `domain/clientapp` и `usecases/clientapp`.
//!
//! - доступы к кабинету (`ClientAppAccess`, `DbClientAppAccesses`) — здесь: статус выражен типом, у каждого
//!   статуса только допустимые из него переходы; переход пишется в БД условием на прежний статус, и если статус
//!   успел измениться в другом запросе — `CLIENT_APP_ACCESS_CHANGED`;
//! - настройка «Кабинет включён» (`DbClientAppSettings` с аудитом) — [`settings`];
//! - управление из CRM (`ClientAppAdmin`) — [`admin`];
//! - ответ аккаунта на приглашение и удаление аккаунта (`ClientAppConnections`, `ClientAppAccountDeletion`) —
//!   [`connections`];
//! - «Не придём» (`DbClientAppAbsenceNotices`) — [`notices`];
//! - вход в кабинет: попытки подтверждения — коды и звонки (`ClientAppCodes`, `codes/`) — [`codes`], сеансы
//!   (`ClientAppSessions`) — [`sessions`], оплата подтверждений (`VerificationBilling`) — [`billing`], сам вход и
//!   доставка кода (`ClientAppSignIn`, `ClientAppAccounts`, `VerificationCodeDelivery`) — [`sign_in`].
//!
//! Моменты приглашений и переходов — аргумент `now` (в Kotlin — `clock` репозитория).

use athletica_core::auth::{CONNECTED_ACCESS_IDS, ClientProfileCtx, EmployeeCtx};
use athletica_core::enums::ClientAppAccessStatus;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientAppAccessId, ClientId, GroupId, OrgId, TaskId};
use i18n::clientapp::CLIENT_APP_ACCESS_CHANGED;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::client_contacts::PhoneDigits;

pub mod admin;
pub mod billing;
pub mod codes;
pub mod connections;
pub mod notices;
pub mod sessions;
pub mod settings;
pub mod sign_in;

/// Не чаще одного напоминания о приглашении за этот интервал (`REMIND_INTERVAL`).
pub const REMIND_INTERVAL: SignedDuration = SignedDuration::from_hours(24);

/// Как часто запросы профиля обновляют время последней активности доступа (`TOUCH_INTERVAL`).
const TOUCH_INTERVAL: SignedDuration = SignedDuration::from_mins(5);

/// Данные хранимого доступа, общие для всех его статусов (`ClientAppAccessRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessRecord {
    /// Идентификатор доступа.
    pub id: ClientAppAccessId,
    /// Организация клиента.
    pub org_id: OrgId,
    /// Клиент, к данным которого даёт доступ номер.
    pub client_id: ClientId,
    /// Номер телефона в виде для сравнения.
    pub phone: PhoneDigits,
    /// Момент последнего уведомления о приглашении: самого приглашения или напоминания.
    pub invited_at: Timestamp,
    /// Название канала, которым ушло последнее уведомление; `None` — уведомление не отправлялось.
    pub invite_channel: Option<String>,
    /// Момент последней смены статуса.
    pub status_changed_at: Timestamp,
    /// Последняя активность по профилю этой организации; `None` — активности не было.
    pub last_seen_at: Option<Timestamp>,
}

/// Номер записан у клиента, но не приглашён; строки в БД нет.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotInvitedAccess {
    /// Организация клиента.
    pub org_id: OrgId,
    /// Клиент.
    pub client_id: ClientId,
    /// Номер телефона.
    pub phone: PhoneDigits,
}

/// Номер приглашён, владелец ещё не подключился.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitedAccess(AccessRecord);

/// Владелец номера подключён и видит данные клиента.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedAccess(AccessRecord);

/// Владелец номера сообщил, что приглашение не для него. Пригласить снова можно только из карточки клиента.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotMeAccess(AccessRecord);

/// Доступ отключён. Пригласить снова можно только из карточки клиента.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisabledAccess(AccessRecord);

/// Доступ к кабинету по паре «клиент организации — номер» в одном из статусов.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientAppAccess {
    /// Не приглашён.
    NotInvited(NotInvitedAccess),
    /// Приглашён.
    Invited(InvitedAccess),
    /// Подключён.
    Connected(ConnectedAccess),
    /// «Это не я».
    NotMe(NotMeAccess),
    /// Отключён.
    Disabled(DisabledAccess),
}

impl ClientAppAccess {
    /// Статус доступа.
    pub fn status(&self) -> ClientAppAccessStatus {
        match self {
            Self::NotInvited(_) => ClientAppAccessStatus::NotInvited,
            Self::Invited(_) => ClientAppAccessStatus::Invited,
            Self::Connected(_) => ClientAppAccessStatus::Connected,
            Self::NotMe(_) => ClientAppAccessStatus::NotMe,
            Self::Disabled(_) => ClientAppAccessStatus::Disabled,
        }
    }

    /// Данные хранимого доступа; `None` — номер не приглашён.
    pub fn record(&self) -> Option<&AccessRecord> {
        match self {
            Self::NotInvited(_) => None,
            Self::Invited(it) => Some(&it.0),
            Self::Connected(it) => Some(&it.0),
            Self::NotMe(it) => Some(&it.0),
            Self::Disabled(it) => Some(&it.0),
        }
    }

    /// Номер телефона.
    pub fn phone(&self) -> &PhoneDigits {
        match self {
            Self::NotInvited(it) => &it.phone,
            Self::Invited(it) => &it.0.phone,
            Self::Connected(it) => &it.0.phone,
            Self::NotMe(it) => &it.0.phone,
            Self::Disabled(it) => &it.0.phone,
        }
    }
}

impl NotInvitedAccess {
    /// Приглашает номер в момент [now]; [channel] — название канала, которым ушло уведомление, `None` — не ушло.
    pub async fn invite(
        self,
        tx: &mut PgConnection,
        channel: Option<&str>,
        now: Timestamp,
    ) -> Result<InvitedAccess, AppError> {
        ensure_phone_in_contacts(tx, self.org_id, self.client_id, &self.phone).await?;
        let id = ClientAppAccessId::generate();
        sqlx::query(
            "INSERT INTO client_app_access (id, org_id, client_id, phone_digits, status, invited_at, invite_channel, status_changed_at)
             VALUES ($1, $2, $3, $4, 'INVITED', $5, $6, $5)",
        )
        .bind(id)
        .bind(self.org_id)
        .bind(self.client_id)
        .bind(self.phone.as_str())
        .bind(now.to_sqlx())
        .bind(channel)
        .execute(tx)
        .await
        .on_violation("uq_client_app_access_org_client_phone", access_changed)?;
        Ok(InvitedAccess(AccessRecord {
            id,
            org_id: self.org_id,
            client_id: self.client_id,
            phone: self.phone,
            invited_at: now,
            invite_channel: channel.map(str::to_owned),
            status_changed_at: now,
            last_seen_at: None,
        }))
    }
}

impl InvitedAccess {
    /// Данные доступа.
    pub fn record(&self) -> &AccessRecord {
        &self.0
    }

    /// Момент, с которого можно напомнить о приглашении: через сутки после прошлого уведомления.
    pub fn remind_available_at(&self) -> Timestamp {
        self.0.invited_at + REMIND_INTERVAL
    }

    /// Подключает владельца номера в момент [now]: он начинает видеть данные клиента.
    pub async fn connect(
        self,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<ConnectedAccess, AppError> {
        Ok(ConnectedAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::Invited,
                ClientAppAccessStatus::Connected,
                None,
                now,
            )
            .await?,
        ))
    }

    /// Отмечает в момент [now], что владелец номера отказался от приглашения: «Это не я».
    pub async fn reject_as_not_me(
        self,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<NotMeAccess, AppError> {
        Ok(NotMeAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::Invited,
                ClientAppAccessStatus::NotMe,
                None,
                now,
            )
            .await?,
        ))
    }

    /// Отключает доступ в момент [now].
    pub async fn disable(
        self,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<DisabledAccess, AppError> {
        Ok(DisabledAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::Invited,
                ClientAppAccessStatus::Disabled,
                None,
                now,
            )
            .await?,
        ))
    }

    /// Отмечает напоминание о приглашении в момент [now] каналом [channel] (`None` — уведомление не ушло).
    /// Раньше [`Self::remind_available_at`] — `CLIENT_APP_REMIND_TOO_SOON`.
    pub async fn remind(
        self,
        tx: &mut PgConnection,
        channel: Option<&str>,
        now: Timestamp,
    ) -> Result<Self, AppError> {
        athletica_core::ensure!(
            now >= self.remind_available_at(),
            "CLIENT_APP_REMIND_TOO_SOON",
            i18n::clientapp::CLIENT_APP_REMIND_TOO_SOON
        );
        let updated = sqlx::query(
            "UPDATE client_app_access SET invited_at = $1, invite_channel = $2
             WHERE id = $3 AND org_id = $4 AND status = 'INVITED' AND invited_at = $5",
        )
        .bind(now.to_sqlx())
        .bind(channel)
        .bind(self.0.id)
        .bind(self.0.org_id)
        .bind(self.0.invited_at.to_sqlx())
        .execute(tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(updated == 1, access_changed());
        Ok(Self(AccessRecord {
            invited_at: now,
            invite_channel: channel.map(str::to_owned),
            ..self.0
        }))
    }
}

impl ConnectedAccess {
    /// Данные доступа.
    pub fn record(&self) -> &AccessRecord {
        &self.0
    }

    /// Отключает доступ в момент [now]. Сеансы аккаунта номера не завершаются.
    pub async fn disable(
        self,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<DisabledAccess, AppError> {
        Ok(DisabledAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::Connected,
                ClientAppAccessStatus::Disabled,
                None,
                now,
            )
            .await?,
        ))
    }
}

impl NotMeAccess {
    /// Данные доступа.
    pub fn record(&self) -> &AccessRecord {
        &self.0
    }

    /// Приглашает номер снова в момент [now]; [channel] — канал уведомления, `None` — не ушло.
    pub async fn invite(
        self,
        tx: &mut PgConnection,
        channel: Option<&str>,
        now: Timestamp,
    ) -> Result<InvitedAccess, AppError> {
        Ok(InvitedAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::NotMe,
                ClientAppAccessStatus::Invited,
                Some(channel),
                now,
            )
            .await?,
        ))
    }
}

impl DisabledAccess {
    /// Данные доступа.
    pub fn record(&self) -> &AccessRecord {
        &self.0
    }

    /// Приглашает номер снова в момент [now]; [channel] — канал уведомления, `None` — не ушло.
    pub async fn invite(
        self,
        tx: &mut PgConnection,
        channel: Option<&str>,
        now: Timestamp,
    ) -> Result<InvitedAccess, AppError> {
        Ok(InvitedAccess(
            moved(
                self.0,
                tx,
                ClientAppAccessStatus::Disabled,
                ClientAppAccessStatus::Invited,
                Some(channel),
                now,
            )
            .await?,
        ))
    }
}

/// Переводит доступ [record] из статуса [from] в [to] в момент [now]; [reinvite] — заодно обновить момент и канал
/// приглашения (`Some(канал)`). Статус успел измениться или номера уже нет в контактах —
/// `CLIENT_APP_ACCESS_CHANGED`.
async fn moved(
    record: AccessRecord,
    tx: &mut PgConnection,
    from: ClientAppAccessStatus,
    to: ClientAppAccessStatus,
    reinvite: Option<Option<&str>>,
    now: Timestamp,
) -> Result<AccessRecord, AppError> {
    if reinvite.is_some() {
        ensure_phone_in_contacts(tx, record.org_id, record.client_id, &record.phone).await?;
    }
    let updated = sqlx::query(
        "UPDATE client_app_access
         SET status = $1, status_changed_at = $2,
             invited_at = CASE WHEN $3 THEN $2 ELSE invited_at END,
             invite_channel = CASE WHEN $3 THEN $4 ELSE invite_channel END
         WHERE id = $5 AND org_id = $6 AND status = $7",
    )
    .bind(status_name(to))
    .bind(now.to_sqlx())
    .bind(reinvite.is_some())
    .bind(reinvite.flatten())
    .bind(record.id)
    .bind(record.org_id)
    .bind(status_name(from))
    .execute(tx)
    .await?
    .rows_affected();
    athletica_core::ensure!(updated == 1, access_changed());
    Ok(match reinvite {
        None => AccessRecord {
            status_changed_at: now,
            ..record
        },
        Some(channel) => AccessRecord {
            status_changed_at: now,
            invited_at: now,
            invite_channel: channel.map(str::to_owned),
            ..record
        },
    })
}

/// Блокирует клиента [client_id] организации [org_id] до конца транзакции и проверяет, что номер [phone] всё ещё
/// в его контактах. Ту же блокировку берёт замена контактов клиента, поэтому номер, удалённый параллельным
/// запросом, приглашение не получит.
async fn ensure_phone_in_contacts(
    tx: &mut PgConnection,
    org_id: OrgId,
    client_id: ClientId,
    phone: &PhoneDigits,
) -> Result<(), AppError> {
    sqlx::query("SELECT 1 FROM clients WHERE id = $1 AND org_id = $2 FOR UPDATE")
        .bind(client_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?;
    let in_contacts: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM client_contacts
         WHERE org_id = $1 AND client_id = $2 AND type = 'PHONE' AND normalized_phone(value) = $3
         LIMIT 1",
    )
    .bind(org_id)
    .bind(client_id)
    .bind(phone.as_str())
    .fetch_optional(tx)
    .await?;
    athletica_core::ensure!(in_contacts.is_some(), access_changed());
    Ok(())
}

/// Статус доступа изменился в другом запросе.
fn access_changed() -> AppError {
    AppError::domain("CLIENT_APP_ACCESS_CHANGED", CLIENT_APP_ACCESS_CHANGED)
}

/// Имя статуса в колонке `status` — как имя варианта в JSON (`INVITED`).
fn status_name(status: ClientAppAccessStatus) -> &'static str {
    match status {
        ClientAppAccessStatus::NotInvited => "NOT_INVITED",
        ClientAppAccessStatus::Invited => "INVITED",
        ClientAppAccessStatus::Connected => "CONNECTED",
        ClientAppAccessStatus::NotMe => "NOT_ME",
        ClientAppAccessStatus::Disabled => "DISABLED",
    }
}

/// Строка выборки доступов: у неприглашённого номера колонки доступа пусты.
#[derive(sqlx::FromRow)]
struct AccessRow {
    /// Организация.
    org_id: OrgId,
    /// Клиент.
    client_id: ClientId,
    /// Номер.
    phone_digits: String,
    /// Доступ; `None` — номер не приглашён.
    id: Option<ClientAppAccessId>,
    /// Статус.
    status: Option<String>,
    /// Момент приглашения.
    invited_at: Option<jiff_sqlx::Timestamp>,
    /// Канал приглашения.
    invite_channel: Option<String>,
    /// Момент смены статуса.
    status_changed_at: Option<jiff_sqlx::Timestamp>,
    /// Последняя активность.
    last_seen_at: Option<jiff_sqlx::Timestamp>,
}

impl AccessRow {
    /// Доступ из строки; строка без `id` — номер без приглашения.
    fn into_access(self) -> Result<ClientAppAccess, AppError> {
        let phone = PhoneDigits::from(&self.phone_digits)
            .ok_or_else(|| AppError::Internal(anyhow::anyhow!("пустой номер доступа")))?;
        let Some(id) = self.id else {
            return Ok(ClientAppAccess::NotInvited(NotInvitedAccess {
                org_id: self.org_id,
                client_id: self.client_id,
                phone,
            }));
        };
        let missing = || AppError::Internal(anyhow::anyhow!("неполная строка доступа {id}"));
        let record = AccessRecord {
            id,
            org_id: self.org_id,
            client_id: self.client_id,
            phone,
            invited_at: self.invited_at.ok_or_else(missing)?.to_jiff(),
            invite_channel: self.invite_channel,
            status_changed_at: self.status_changed_at.ok_or_else(missing)?.to_jiff(),
            last_seen_at: self.last_seen_at.map(|it| it.to_jiff()),
        };
        Ok(match self.status.as_deref() {
            Some("INVITED") => ClientAppAccess::Invited(InvitedAccess(record)),
            Some("CONNECTED") => ClientAppAccess::Connected(ConnectedAccess(record)),
            Some("NOT_ME") => ClientAppAccess::NotMe(NotMeAccess(record)),
            Some("DISABLED") => ClientAppAccess::Disabled(DisabledAccess(record)),
            other => {
                return Err(AppError::Internal(anyhow::anyhow!(
                    "статус {other:?} не хранится в БД: доступ {id}"
                )));
            }
        })
    }
}

/// Доступы из строк [rows].
fn accesses(rows: Vec<AccessRow>) -> Result<Vec<ClientAppAccess>, AppError> {
    rows.into_iter().map(AccessRow::into_access).collect()
}

/// Доступы по каждому телефону клиента [client_id] организации [ctx] в порядке контактов, по одному на номер;
/// номер без приглашения — [`ClientAppAccess::NotInvited`].
pub async fn by_client(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<Vec<ClientAppAccess>, AppError> {
    let rows: Vec<AccessRow> = sqlx::query_as(
        "SELECT $1::uuid AS org_id, $2::uuid AS client_id, p.digits AS phone_digits,
                a.id, a.status, a.invited_at, a.invite_channel, a.status_changed_at, a.last_seen_at
         FROM (
             SELECT normalized_phone(value) AS digits, min(position) AS position
             FROM client_contacts
             WHERE org_id = $1 AND client_id = $2 AND type = 'PHONE'
             GROUP BY 1
         ) p
         LEFT JOIN client_app_access a
             ON a.org_id = $1 AND a.client_id = $2 AND a.phone_digits = p.digits
         WHERE p.digits <> ''
         ORDER BY p.position",
    )
    .bind(ctx.org_id)
    .bind(client_id)
    .fetch_all(tx)
    .await?;
    accesses(rows)
}

/// Неприглашённые номера активных клиентов организации [ctx] — для массового приглашения; [group_ids] `None` —
/// все клиенты, иначе только участники этих групп.
pub async fn not_invited(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    group_ids: Option<&[GroupId]>,
) -> Result<Vec<NotInvitedAccess>, AppError> {
    let rows: Vec<(ClientId, String)> = sqlx::query_as(
        "SELECT DISTINCT cc.client_id, normalized_phone(cc.value) AS phone_digits
         FROM client_contacts cc
         JOIN clients c ON c.id = cc.client_id AND c.org_id = cc.org_id AND c.state = 'ACTIVE'
         WHERE cc.org_id = $1 AND cc.type = 'PHONE' AND normalized_phone(cc.value) <> ''
           AND ($2 OR EXISTS (
               SELECT 1 FROM enrollments e
               WHERE e.client_id = c.id AND e.left_at IS NULL AND e.group_id = ANY($3)
           ))
           AND NOT EXISTS (
               SELECT 1 FROM client_app_access a
               WHERE a.org_id = cc.org_id AND a.client_id = cc.client_id AND a.phone_digits = normalized_phone(cc.value)
           )
         ORDER BY cc.client_id, phone_digits",
    )
    .bind(ctx.org_id)
    .bind(group_ids.is_none())
    .bind(group_ids.unwrap_or_default())
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|(client_id, digits)| {
            Ok(NotInvitedAccess {
                org_id: ctx.org_id,
                client_id,
                phone: PhoneDigits::from(&digits)
                    .ok_or_else(|| AppError::Internal(anyhow::anyhow!("пустой номер")))?,
            })
        })
        .collect()
}

/// Доступы номера [phone] во всех организациях, которые сейчас могут давать данные: кабинет организации включён,
/// клиент не в архиве, номер в контактах. Остальные сохраняют статус, но не возвращаются — восстановление клиента
/// или включение кабинета возвращает их как были.
pub async fn by_phone(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
) -> Result<Vec<ClientAppAccess>, AppError> {
    let rows: Vec<AccessRow> = sqlx::query_as(
        "SELECT a.org_id, a.client_id, a.phone_digits, a.id, a.status, a.invited_at, a.invite_channel,
                a.status_changed_at, a.last_seen_at
         FROM client_app_access a
         JOIN organizations o ON o.id = a.org_id AND o.client_app_enabled
         JOIN clients c ON c.id = a.client_id AND c.org_id = a.org_id AND c.state = 'ACTIVE'
         WHERE a.phone_digits = $1
           AND EXISTS (
               SELECT 1 FROM client_contacts cc
               WHERE cc.org_id = a.org_id AND cc.client_id = a.client_id AND cc.type = 'PHONE'
                 AND normalized_phone(cc.value) = a.phone_digits
           )
         ORDER BY a.invited_at DESC, a.id",
    )
    .bind(phone.as_str())
    .fetch_all(tx)
    .await?;
    accesses(rows)
}

/// Все хранимые доступы номера [phone] во всех организациях, в том числе с выключенным кабинетом, у клиентов в
/// архиве и у номеров, которых уже нет в контактах, — для удаления аккаунта. Строки блокируются до конца
/// транзакции: параллельная смена статуса ждёт, а не ломает удаление.
pub async fn all_by_phone(
    tx: &mut PgConnection,
    phone: &PhoneDigits,
) -> Result<Vec<ClientAppAccess>, AppError> {
    let rows: Vec<AccessRow> = sqlx::query_as(
        "SELECT org_id, client_id, phone_digits, id, status, invited_at, invite_channel, status_changed_at, last_seen_at
         FROM client_app_access
         WHERE phone_digits = $1
         ORDER BY invited_at DESC, id
         FOR UPDATE",
    )
    .bind(phone.as_str())
    .fetch_all(tx)
    .await?;
    accesses(rows)
}

/// Отмечает активность профиля [profile] в момент [now] — время последней активности доступа, которое видит
/// организация. Пишет, только если доступ подключён и с прошлой отметки прошло больше 5 минут; доступы других
/// организаций не трогает.
pub async fn touch(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(&format!(
        "UPDATE client_app_access SET last_seen_at = $4
         WHERE id IN ({CONNECTED_ACCESS_IDS})
           AND (last_seen_at IS NULL OR last_seen_at < $5)"
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(now.to_sqlx())
    .bind((now - TOUCH_INTERVAL).to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}

/// Закрепляет задачу [task_id] «Проверьте номер телефона» за доступом [access] после «Это не я»; `false` — у доступа
/// уже есть открытая такая задача, новую создавать не нужно.
pub async fn reserve_not_me_task(
    tx: &mut PgConnection,
    access: &NotMeAccess,
    task_id: TaskId,
) -> Result<bool, AppError> {
    let updated = sqlx::query(
        "UPDATE client_app_access a SET not_me_task_id = $1
         WHERE a.id = $2 AND a.org_id = $3 AND a.status = 'NOT_ME'
           AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.id = a.not_me_task_id AND t.status <> 'COMPLETED')",
    )
    .bind(task_id)
    .bind(access.0.id)
    .bind(access.0.org_id)
    .execute(tx)
    .await?
    .rows_affected();
    Ok(updated == 1)
}

#[cfg(test)]
mod tests;
