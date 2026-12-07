//! Каналы связи организации — аналог `domain/channels`: интеграции (`DbChannelIntegrations`,
//! `DbChannelIntegration`, `AuditChannelIntegrations`), связки «адрес чата ↔ клиент» (`DbChannelBindings`),
//! чаты связанных каналов (`DbChannelChats`) и граница проверки настроек у провайдера
//! ([`ChannelConfigVerifier`]).
//!
//! Отправка через провайдера (`ChannelTransport`, `senderById`) — дело воркера доставки (`server::workers::messages`): запрос
//! только ставит доставку в очередь (`domain::deliveries`). Секреты конфига в журнал аудита не попадают.

use std::future::Future;
use std::pin::Pin;

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::ContactType;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ChannelBindingId, ChannelIntegrationId, ClientContactId, ClientId};
use athletica_core::lang::Lang;
use athletica_core::messaging::{ChannelAddressing, ChannelConfig};
use athletica_core::values::NonBlankName;
use i18n::clients::CLIENT_NOT_FOUND;
use i18n::messaging::{CHAT_ALREADY_LINKED, TELEGRAM_BOT_IN_USE};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::audit::{self, AuditAction};
use crate::client_contacts;

/// Тип сущности интеграции в журнале аудита.
const AUDIT_ENTITY: &str = "channel_integration";

/// Ограничение «один бот — одна интеграция во всей системе».
const BOT_TOKEN_UNIQUE: &str = "uq_channel_integrations_telegram_token";

/// Настроенная интеграция канала связи — объект отправки; настройки провайдера наружу не отдаются.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelIntegration {
    /// Идентификатор интеграции.
    pub id: ChannelIntegrationId,
    /// Отображаемое имя.
    pub name: String,
    /// Активна ли интеграция.
    pub enabled: bool,
    /// Способ адресации вида канала.
    addressing: ChannelAddressing,
}

impl ChannelIntegration {
    /// Адрес получателя-клиента [client_id] в адресном пространстве канала: прямой канал — контакт [contact_id]
    /// или первый подходящий (`CONTACT_NOT_FOUND`, `CLIENT_HAS_NO_CONTACT`), связанный — адрес из связки, с
    /// которого клиент писал последним (`CLIENT_NOT_LINKED`); [contact_id] им не нужен.
    pub async fn recipient_address(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        client_id: ClientId,
        contact_id: Option<ClientContactId>,
    ) -> Result<String, AppError> {
        match self.addressing {
            ChannelAddressing::ByContact(_) => {
                let candidates: Vec<_> = client_contacts::by_client(ctx, tx, client_id)
                    .await?
                    .into_iter()
                    .filter(|it| self.addressing.accepts(it.kind))
                    .collect();
                let chosen = match contact_id {
                    Some(id) => athletica_core::ensure_some!(
                        candidates.into_iter().find(|it| it.id == id),
                        "CONTACT_NOT_FOUND",
                        "Контакт не найден или не подходит для канала"
                    ),
                    None => athletica_core::ensure_some!(
                        candidates.into_iter().next(),
                        "CLIENT_HAS_NO_CONTACT",
                        "У клиента нет контакта для этого канала"
                    ),
                };
                Ok(chosen.value)
            }
            ChannelAddressing::ByBinding => Ok(athletica_core::ensure_some!(
                address_for(ctx.into(), tx, self.id, client_id).await?,
                "CLIENT_NOT_LINKED",
                "Клиент не привязан к этому каналу"
            )),
        }
    }
}

/// Интеграция [id] организации [ctx]; нет или чужая — `CHANNEL_NOT_FOUND`. Строка блокируется от удаления до
/// конца транзакции (`FOR KEY SHARE`): параллельное [`remove`] не удалит канал между выбором и записью доставки.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
) -> Result<ChannelIntegration, AppError> {
    let row: Option<(ChannelIntegrationId, String, String, bool)> = sqlx::query_as(
        "SELECT id, name, config::text AS config, enabled
         FROM channel_integrations
         WHERE id = $1 AND org_id = $2
         FOR KEY SHARE",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (id, name, config, enabled) = row.ok_or_else(channel_not_found)?;
    Ok(ChannelIntegration {
        id,
        name,
        enabled,
        addressing: ChannelConfig::from_json(&config)?.addressing(),
    })
}

/// Включённые интеграции организации [ctx], которые пишут на контакт типа [kind], по идентификатору —
/// `ChannelIntegrations.enabledFor`.
pub async fn enabled_for(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    kind: ContactType,
) -> Result<Vec<ChannelIntegration>, AppError> {
    let rows: Vec<(ChannelIntegrationId, String, String, bool)> = sqlx::query_as(
        "SELECT id, name, config::text AS config, enabled FROM channel_integrations
         WHERE org_id = $1 AND enabled ORDER BY id",
    )
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    let mut found = Vec::new();
    for (id, name, config, enabled) in rows {
        let addressing = ChannelConfig::from_json(&config)?.addressing();
        if addressing.accepts(kind) {
            found.push(ChannelIntegration {
                id,
                name,
                enabled,
                addressing,
            });
        }
    }
    Ok(found)
}

/// Добавляет новую активную интеграцию [id] с именем [name] и настройками [config]; бот уже подключён к
/// другой интеграции — `TELEGRAM_BOT_IN_USE`. Аудит — `update` с именем и видом канала, без секретов.
pub async fn add(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
    name: &NonBlankName,
    config: &ChannelConfig,
) -> Result<(), AppError> {
    ensure_bot_not_in_use(ctx.lang, tx, id, config).await?;
    sqlx::query(
        "INSERT INTO channel_integrations (id, org_id, name, config, enabled)
         VALUES ($1, $2, $3, $4::jsonb, true)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(name.as_str())
    .bind(config.to_json())
    .execute(&mut *tx)
    .await
    .on_violation(BOT_TOKEN_UNIQUE, || bot_in_use(ctx.lang))?;
    let data = json!({"name": name.as_str(), "kind": config.kind(), "enabled": true});
    audit::log(ctx, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await
}

/// Сохранённые настройки интеграции [id] вместе с секретами — для слияния с частичным изменением; нет или
/// чужая — `CHANNEL_NOT_FOUND`.
pub async fn config(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
) -> Result<ChannelConfig, AppError> {
    let config: Option<String> = sqlx::query_scalar(
        "SELECT config::text AS config FROM channel_integrations WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    ChannelConfig::from_json(&config.ok_or_else(channel_not_found)?)
}

/// Меняет имя и настройки интеграции [id], не трогая включённость; нет или чужая — `CHANNEL_NOT_FOUND`.
pub async fn update(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
    name: &NonBlankName,
    config: &ChannelConfig,
) -> Result<(), AppError> {
    ensure_bot_not_in_use(ctx.lang, tx, id, config).await?;
    let updated = sqlx::query(
        "UPDATE channel_integrations
         SET name = $3, config = $4::jsonb
         WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(name.as_str())
    .bind(config.to_json())
    .execute(&mut *tx)
    .await
    .on_violation(BOT_TOKEN_UNIQUE, || bot_in_use(ctx.lang))?
    .rows_affected();
    if updated == 0 {
        return Err(channel_not_found());
    }
    let data = json!({"name": name.as_str(), "kind": config.kind()});
    audit::log(ctx, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await
}

/// Включает или выключает интеграцию [id] без проверки у провайдера; нет или чужая — `CHANNEL_NOT_FOUND`.
pub async fn set_enabled(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
    enabled: bool,
) -> Result<(), AppError> {
    let updated =
        sqlx::query("UPDATE channel_integrations SET enabled = $3 WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(ctx.org_id)
            .bind(enabled)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if updated == 0 {
        return Err(channel_not_found());
    }
    let data = json!({ "enabled": enabled });
    audit::log(ctx, tx, AuditAction::Update, AUDIT_ENTITY, id, Some(data)).await
}

/// Удаляет интеграцию [id]. Через канал уже шли сообщения (доставки или входящие) — `CHANNEL_IN_USE`: история
/// ссылается на канал, его отключают. Строка блокируется до проверки, поэтому параллельная отправка либо успеет
/// и будет учтена, либо получит `CHANNEL_NOT_FOUND`. Как в Kotlin, интеграция другой организации или несуществующая
/// удаляется «успешно» — ничего не меняется, кроме записи в журнале.
pub async fn remove(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
) -> Result<(), AppError> {
    sqlx::query("SELECT id FROM channel_integrations WHERE id = $1 AND org_id = $2 FOR UPDATE")
        .bind(id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
    let used: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM message_deliveries WHERE channel_integration_id = $1 AND org_id = $2
         ) OR EXISTS (
             SELECT 1 FROM inbound_receipts WHERE integration_id = $1 AND org_id = $2
         )",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_one(&mut *tx)
    .await?;
    athletica_core::ensure!(
        !used,
        "CHANNEL_IN_USE",
        "Через канал уже шли сообщения — отключите его вместо удаления"
    );
    sqlx::query("DELETE FROM channel_integrations WHERE id = $1 AND org_id = $2")
        .bind(id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
    audit::log(ctx, tx, AuditAction::Delete, AUDIT_ENTITY, id, None).await
}

/// `TELEGRAM_BOT_IN_USE`, если бот из [config] уже подключён к другой интеграции любой организации: один бот
/// опрашивается только одной интеграцией.
async fn ensure_bot_not_in_use(
    lang: Lang,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
    config: &ChannelConfig,
) -> Result<(), AppError> {
    let ChannelConfig::TelegramBot { bot_token, .. } = config else {
        return Ok(());
    };
    let in_use: bool = sqlx::query_scalar(
        "SELECT EXISTS (
             SELECT 1 FROM channel_integrations
             WHERE config ->> 'type' = 'telegram_bot' AND config ->> 'botToken' = $1 AND id <> $2
         )",
    )
    .bind(bot_token)
    .bind(id)
    .fetch_one(tx)
    .await?;
    if in_use {
        return Err(bot_in_use(lang));
    }
    Ok(())
}

/// Ошибка «бот уже подключён к другой интеграции».
fn bot_in_use(lang: Lang) -> AppError {
    AppError::domain("TELEGRAM_BOT_IN_USE", TELEGRAM_BOT_IN_USE.get(lang))
}

/// Ошибка «интеграция канала не найдена» (`channelNotFound`): по-русски при любом языке, как в Kotlin.
pub fn channel_not_found() -> AppError {
    AppError::domain("CHANNEL_NOT_FOUND", "Интеграция канала не найдена")
}

/// Привязывает адрес [address] интеграции [integration_id] к клиенту [client_id] организации [actor]. Клиента нет
/// в организации — `NOT_FOUND`; адрес уже привязан, в том числе параллельным запросом, — `CHAT_ALREADY_LINKED`:
/// перепривязки нет, спор разрешает уникальный индекс.
pub async fn link(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    client_id: ClientId,
    address: &str,
) -> Result<(), AppError> {
    let client_exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM clients WHERE id = $1 AND org_id = $2)")
            .bind(client_id)
            .bind(actor.org_id())
            .fetch_one(&mut *tx)
            .await?;
    athletica_core::ensure!(
        client_exists,
        "NOT_FOUND",
        CLIENT_NOT_FOUND.get(actor.lang())
    );
    let inserted = sqlx::query(
        "INSERT INTO channel_bindings (id, org_id, integration_id, client_id, address)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (integration_id, address) DO NOTHING",
    )
    .bind(ChannelBindingId::generate())
    .bind(actor.org_id())
    .bind(integration_id)
    .bind(client_id)
    .bind(address)
    .execute(tx)
    .await?
    .rows_affected();
    athletica_core::ensure!(
        inserted != 0,
        "CHAT_ALREADY_LINKED",
        CHAT_ALREADY_LINKED.get(actor.lang())
    );
    Ok(())
}

/// Клиент, привязанный к адресу [address] интеграции [integration_id] в организации [actor]; `None` — связки нет.
pub async fn client_for(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
) -> Result<Option<ClientId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT client_id
         FROM channel_bindings
         WHERE integration_id = $1 AND address = $2 AND org_id = $3",
    )
    .bind(integration_id)
    .bind(address)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?)
}

/// Адрес клиента [client_id] в интеграции [integration_id]; из нескольких — с которого клиент писал последним;
/// `None` — клиент не привязан.
pub async fn address_for(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    client_id: ClientId,
) -> Result<Option<String>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT address
         FROM channel_bindings
         WHERE integration_id = $1 AND client_id = $2 AND org_id = $3
         ORDER BY last_inbound_at DESC NULLS LAST, created_at
         LIMIT 1",
    )
    .bind(integration_id)
    .bind(client_id)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?)
}

/// Отмечает, что с адреса [address] интеграции [integration_id] только что пришло входящее. Момент — время базы
/// (`clock_timestamp()`), как в Kotlin: им же отмечает связки опрос Telegram, и порядок «последний писавший» не
/// должен зависеть от того, какой сервер записал входящее.
pub async fn touch_inbound(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE channel_bindings
         SET last_inbound_at = clock_timestamp()
         WHERE integration_id = $1 AND address = $2 AND org_id = $3",
    )
    .bind(integration_id)
    .bind(address)
    .bind(actor.org_id())
    .execute(tx)
    .await?;
    Ok(())
}

/// Собеседник в связанном канале (чат Telegram) — техническая информация о чате, в контакты клиента не попадает.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ChannelChat {
    /// Интеграция канала, в которой идёт чат.
    pub integration_id: ChannelIntegrationId,
    /// Адрес чата в адресном пространстве канала.
    pub address: String,
    /// Отображаемое имя собеседника.
    pub display_name: String,
    /// Имя пользователя без `@`; `None` — не задано.
    pub username: Option<String>,
    /// Номер, присланный самим собеседником; `None` — не присылал.
    pub phone: Option<String>,
}

/// Создаёт или обновляет чат [address] интеграции [integration_id] и возвращает его состояние: имя и username
/// перезаписываются, [phone] — только если передан (`None` не затирает сохранённый номер).
pub async fn upsert_chat(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
    display_name: &str,
    username: Option<&str>,
    phone: Option<&str>,
) -> Result<ChannelChat, AppError> {
    Ok(sqlx::query_as(
        "INSERT INTO channel_chats (id, org_id, integration_id, address, display_name, username, phone)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (integration_id, address) DO UPDATE
         SET display_name = excluded.display_name,
             username = excluded.username,
             phone = COALESCE(excluded.phone, channel_chats.phone)
         RETURNING integration_id, address, display_name, username, phone",
    )
    .bind(Uuid::now_v7())
    .bind(actor.org_id())
    .bind(integration_id)
    .bind(address)
    .bind(display_name)
    .bind(username)
    .bind(phone)
    .fetch_one(tx)
    .await?)
}

/// Чат [address] интеграции [integration_id] организации [actor]; `None` — такого чата нет.
pub async fn chat_by_address(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
) -> Result<Option<ChannelChat>, AppError> {
    Ok(sqlx::query_as(
        "SELECT integration_id, address, display_name, username, phone
         FROM channel_chats
         WHERE integration_id = $1 AND address = $2 AND org_id = $3",
    )
    .bind(integration_id)
    .bind(address)
    .bind(actor.org_id())
    .fetch_optional(tx)
    .await?)
}

/// Результат проверки настроек у провайдера: трейт используется как `dyn`, поэтому future — в коробке.
pub type VerifierFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ChannelConfig, AppError>> + Send + 'a>>;

/// Проверка настроек канала у провайдера перед сохранением (`ChannelConfigVerifier`). Обращается к внешнему
/// сервису, поэтому вызывается вне транзакции.
pub trait ChannelConfigVerifier: Send + Sync {
    /// Проверяет [config] и возвращает его, дополненный данными провайдера (имя бота); отказ провайдера —
    /// доменная ошибка с кодом вида канала и текстом на языке [lang].
    fn verified(&self, lang: Lang, config: ChannelConfig) -> VerifierFuture<'_>;
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::ContactType;
    use athletica_core::testing::TestDb;

    use super::*;
    use crate::testing::MessagingFixture;

    fn bot(token: &str) -> ChannelConfig {
        ChannelConfig::TelegramBot {
            bot_token: token.into(),
            bot_username: String::new(),
        }
    }

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn add_update_enable_and_remove_with_audit_without_secrets() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let id = ChannelIntegrationId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        add(&ctx, &mut tx, id, &name("Бот"), &bot("1:secret-token-x"))
            .await
            .unwrap();
        let stored: String =
            sqlx::query_scalar("SELECT config::text FROM channel_integrations WHERE id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&stored).unwrap(),
            json!({"type": "telegram_bot", "botToken": "1:secret-token-x"})
        );
        let named = ChannelConfig::TelegramBot {
            bot_token: "1:secret-token-x".into(),
            bot_username: "club_bot".into(),
        };
        update(
            &ctx,
            &mut tx,
            id,
            &name(r#"Клуб "Динамо", "kind":"x"#),
            &named,
        )
        .await
        .unwrap();
        assert_eq!(config(&ctx, &mut tx, id).await.unwrap(), named);
        set_enabled(&ctx, &mut tx, id, false).await.unwrap();
        assert!(!by_id(&ctx, &mut tx, id).await.unwrap().enabled);
        remove(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            by_id(&ctx, &mut tx, id).await.unwrap_err().code(),
            "CHANNEL_NOT_FOUND"
        );
        let audit: Vec<(String, Option<serde_json::Value>)> = sqlx::query_as(
            "SELECT action_type, data FROM audit_logs WHERE entity_type = 'channel_integration' ORDER BY created_at, id",
        )
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            audit,
            vec![
                (
                    "update".into(),
                    Some(json!({"name": "Бот", "kind": "TelegramBot", "enabled": true}))
                ),
                (
                    "update".into(),
                    Some(json!({"name": r#"Клуб "Динамо", "kind":"x"#, "kind": "TelegramBot"}))
                ),
                ("update".into(), Some(json!({"enabled": false}))),
                ("delete".into(), None),
            ]
        );
    }

    #[tokio::test]
    async fn other_org_channel_is_not_found_and_not_changed() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let id = fixture.integration(other.org_id, &bot("1:t"), true).await;
        let mut tx = db.pool.begin().await.unwrap();
        for code in [
            set_enabled(&ctx, &mut tx, id, false)
                .await
                .unwrap_err()
                .code()
                .to_owned(),
            config(&ctx, &mut tx, id)
                .await
                .unwrap_err()
                .code()
                .to_owned(),
            update(&ctx, &mut tx, id, &name("x"), &bot("2:t"))
                .await
                .unwrap_err()
                .code()
                .to_owned(),
            by_id(&ctx, &mut tx, id)
                .await
                .unwrap_err()
                .code()
                .to_owned(),
        ] {
            assert_eq!(code, "CHANNEL_NOT_FOUND");
        }
        remove(&ctx, &mut tx, id).await.unwrap();
        assert!(by_id(&other, &mut tx, id).await.unwrap().enabled);
        assert_eq!(config(&other, &mut tx, id).await.unwrap(), bot("1:t"));
    }

    #[tokio::test]
    async fn same_bot_in_other_org_is_rejected_but_own_token_saves() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        fixture
            .integration(other.org_id, &bot("1:same"), true)
            .await;
        let id = ChannelIntegrationId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        let error = add(&ctx, &mut tx, id, &name("Бот"), &bot("1:same"))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TELEGRAM_BOT_IN_USE");
        add(&ctx, &mut tx, id, &name("Бот"), &bot("1:own"))
            .await
            .unwrap();
        update(&ctx, &mut tx, id, &name("Бот"), &bot("1:own"))
            .await
            .unwrap();
        let error = update(&ctx, &mut tx, id, &name("Бот"), &bot("1:same"))
            .await
            .unwrap_err();
        assert_eq!(error.code(), "TELEGRAM_BOT_IN_USE");
    }

    #[tokio::test]
    async fn channel_with_history_cannot_be_removed() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let id = fixture.integration(ctx.org_id, &bot("1:t"), true).await;
        fixture.receipt(ctx.org_id, id, "chat-1", "Привет").await;
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            remove(&ctx, &mut tx, id).await.unwrap_err().code(),
            "CHANNEL_IN_USE"
        );
    }

    #[tokio::test]
    async fn binding_is_not_relinked_and_reply_goes_to_last_written_chat() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let id = fixture.integration(ctx.org_id, &bot("1:t"), true).await;
        let ivanov = fixture.client(ctx.org_id, "Иванов").await;
        let petrov = fixture.client(ctx.org_id, "Петров").await;
        let mut tx = db.pool.begin().await.unwrap();
        let actor: Actor<'_> = (&ctx).into();
        link(actor, &mut tx, id, ivanov, "chat-1").await.unwrap();
        let error = link(actor, &mut tx, id, petrov, "chat-1")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CHAT_ALREADY_LINKED");
        assert_eq!(
            client_for(actor, &mut tx, id, "chat-1").await.unwrap(),
            Some(ivanov)
        );
        link(actor, &mut tx, id, ivanov, "chat-2").await.unwrap();
        touch_inbound(actor, &mut tx, id, "chat-2").await.unwrap();
        assert_eq!(
            address_for(actor, &mut tx, id, ivanov)
                .await
                .unwrap()
                .as_deref(),
            Some("chat-2")
        );
        let foreign = fixture
            .client(db.ctx().await.unwrap().org_id, "Чужой")
            .await;
        assert_eq!(
            link(actor, &mut tx, id, foreign, "chat-3")
                .await
                .unwrap_err()
                .code(),
            "NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn chat_upsert_keeps_phone_when_none() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let id = fixture.integration(ctx.org_id, &bot("1:t"), true).await;
        let mut tx = db.pool.begin().await.unwrap();
        let actor: Actor<'_> = (&ctx).into();
        upsert_chat(
            actor,
            &mut tx,
            id,
            "100",
            "Пётр",
            Some("petr"),
            Some("+79001234567"),
        )
        .await
        .unwrap();
        let chat = upsert_chat(actor, &mut tx, id, "100", "Пётр И.", None, None)
            .await
            .unwrap();
        assert_eq!(chat.display_name, "Пётр И.");
        assert_eq!(chat.username, None);
        assert_eq!(chat.phone.as_deref(), Some("+79001234567"));
        assert_eq!(
            chat_by_address(actor, &mut tx, id, "100").await.unwrap(),
            Some(chat)
        );
        let other = db.ctx().await.unwrap();
        assert_eq!(
            chat_by_address((&other).into(), &mut tx, id, "100")
                .await
                .unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn recipient_address_by_contact_and_by_binding() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let sms = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let telegram = fixture.integration(ctx.org_id, &bot("1:t"), true).await;
        let client = fixture.client(ctx.org_id, "Иванов").await;
        let mut tx = db.pool.begin().await.unwrap();
        let sms = by_id(&ctx, &mut tx, sms).await.unwrap();
        let telegram = by_id(&ctx, &mut tx, telegram).await.unwrap();
        assert_eq!(
            sms.recipient_address(&ctx, &mut tx, client, None)
                .await
                .unwrap_err()
                .code(),
            "CLIENT_HAS_NO_CONTACT"
        );
        fixture
            .contact(ctx.org_id, client, ContactType::Telegram, "@client")
            .await;
        let first = fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79990001122")
            .await;
        let second = fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79993334455")
            .await;
        assert_eq!(
            sms.recipient_address(&ctx, &mut tx, client, None)
                .await
                .unwrap(),
            "+79990001122"
        );
        assert_eq!(
            sms.recipient_address(&ctx, &mut tx, client, Some(second))
                .await
                .unwrap(),
            "+79993334455"
        );
        assert_eq!(
            sms.recipient_address(&ctx, &mut tx, client, Some(ClientContactId::generate()))
                .await
                .unwrap_err()
                .code(),
            "CONTACT_NOT_FOUND"
        );
        assert_eq!(
            telegram
                .recipient_address(&ctx, &mut tx, client, Some(first))
                .await
                .unwrap_err()
                .code(),
            "CLIENT_NOT_LINKED"
        );
        link((&ctx).into(), &mut tx, telegram.id, client, "chat-42")
            .await
            .unwrap();
        assert_eq!(
            telegram
                .recipient_address(&ctx, &mut tx, client, None)
                .await
                .unwrap(),
            "chat-42"
        );
    }
}
