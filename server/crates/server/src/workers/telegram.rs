//! Опрос Telegram Bot API — аналог `TelegramPollingSupervisor`, `TelegramPoller`, `TelegramPollState` и
//! `InboundEvent`.
//!
//! Супервизор ([`Supervisor::reconcile`]) раз в [`RECONCILE_PAUSE`] сверяет включённые Telegram-интеграции всех
//! организаций с запущенными опросами: новые и включённые запускает, отключённые, удалённые, со сменившимся токеном
//! и упавшие — останавливает (упавшие запускаются заново). Одновременный опрос бота несколькими экземплярами
//! сервера исключает аренда в `telegram_poll_state`.
//!
//! Опрос интеграции снимает вебхук и в цикле ([`TelegramPolling::poll_once`]): захватывает аренду, получает пачку
//! `getUpdates` вне транзакции и в одной транзакции проверяет аренду, пишет входящие, чаты, связки и сдвигает
//! offset. Откат транзакции offset не сдвигает — Telegram отдаст те же обновления снова. Служебные ответы бота
//! уходят после коммита («не более одного раза»). Входящие пишутся в организацию интеграции, от имени системы.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use athletica_core::auth::{Actor, SystemCtx};
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, OrgId};
use athletica_core::values::is_kotlin_whitespace;
use domain::channels::{self, ChannelChat};
use domain::inbound::{self, PhoneLinkResult};
use i18n::Lang;
use i18n::messaging::bot;
use sqlx::{PgConnection, PgPool};
use tokio::task::{AbortHandle, JoinSet};

use crate::telegram::{TelegramBotApi, TelegramResult, TgMessage, TgReplyMarkup, TgUpdate};

/// Пауза между сверками супервизора.
pub const RECONCILE_PAUSE: Duration = Duration::from_secs(10);
/// Срок аренды: столько экземпляр может молчать, прежде чем бота заберёт другой.
const LEASE_SECONDS: f64 = 60.0;
/// Максимум обновлений в пачке: обработка пачки должна укладываться в срок аренды.
const BATCH_LIMIT: i64 = 50;
/// Длительность long-poll `getUpdates`.
const POLL_TIMEOUT_SECONDS: u64 = 25;
/// Пауза перед повтором опроса после неудачи.
const RETRY_DELAY: Duration = Duration::from_secs(5);
/// Язык ответов бота и заглушек вложений: системный контекст организации — русский (`SystemContexts.forOrg`).
const LANG: Lang = Lang::Ru;

/// Включённая Telegram-интеграция, которую нужно опрашивать.
#[derive(Clone, PartialEq, Eq)]
pub struct PolledIntegration {
    /// Идентификатор интеграции.
    pub id: ChannelIntegrationId,
    /// Организация интеграции — в ней записываются входящие.
    pub org_id: OrgId,
    /// Токен бота.
    pub token: String,
}

impl PolledIntegration {
    /// Числовой id бота — часть токена до `:`.
    fn bot_id(&self) -> &str {
        self.token.split(':').next().unwrap_or_default()
    }
}

impl std::fmt::Debug for PolledIntegration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PolledIntegration(id={}, orgId={}, botId={})",
            self.id,
            self.org_id,
            self.bot_id()
        )
    }
}

/// Опрос Telegram-интеграций: общие зависимости опросов одного экземпляра сервера.
pub struct TelegramPolling {
    /// Пул базы.
    db: PgPool,
    /// Бизнес-часы: момент получения входящих.
    clock: Arc<dyn Clock>,
    /// Bot API.
    api: Arc<TelegramBotApi>,
    /// Идентификатор экземпляра сервера — владелец аренды.
    owner: String,
}

impl TelegramPolling {
    /// Опросы над базой [db] через [api]; владелец аренды — случайный идентификатор экземпляра.
    pub fn new(db: PgPool, clock: Arc<dyn Clock>, api: Arc<TelegramBotApi>) -> Self {
        Self {
            db,
            clock,
            api,
            owner: uuid::Uuid::now_v7().to_string(),
        }
    }

    /// Включённые Telegram-интеграции всех организаций с непустым токеном — системный запрос без org-скоупа.
    async fn enabled_integrations(&self) -> Result<Vec<PolledIntegration>, AppError> {
        let rows: Vec<(ChannelIntegrationId, OrgId, String)> = sqlx::query_as(
            "SELECT id, org_id, config ->> 'botToken' AS token
             FROM channel_integrations
             WHERE enabled AND config ->> 'type' = 'telegram_bot' AND COALESCE(config ->> 'botToken', '') <> ''
             ORDER BY created_at",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, org_id, token)| PolledIntegration { id, org_id, token })
            .collect())
    }

    /// Бесконечный опрос интеграции [integration]: снять вебхук, затем [`Self::poll_once`] с паузой
    /// [`RETRY_DELAY`] после неудачи. Ошибка прохода — в журнал, опрос продолжается.
    async fn run(self: Arc<Self>, integration: PolledIntegration) {
        tracing::info!("Опрос Telegram запущен: {integration:?}");
        match self.api.delete_webhook(&integration.token).await {
            Ok(TelegramResult::Ok(_)) => {}
            other => tracing::warn!("Не удалось снять вебхук {integration:?}: {other:?}"),
        }
        loop {
            let polled = match self.poll_once(&integration).await {
                Ok(polled) => polled,
                Err(err) => {
                    tracing::error!("Ошибка опроса Telegram {integration:?}: {err:?}");
                    false
                }
            };
            if !polled {
                tokio::time::sleep(RETRY_DELAY).await;
            }
        }
    }

    /// Один цикл опроса. `true` — опрос прошёл (возможно, без обновлений); `false` — аренда у другого экземпляра,
    /// Bot API недоступен или обработка откатилась: стоит подождать перед повтором.
    pub async fn poll_once(&self, integration: &PolledIntegration) -> Result<bool, AppError> {
        let offset = {
            let mut tx = self.db.begin().await?;
            let offset = acquire(&mut tx, integration, &self.owner).await?;
            tx.commit().await?;
            offset
        };
        let Some(offset) = offset else {
            return Ok(false);
        };
        let updates = match self
            .api
            .get_updates(
                &integration.token,
                offset,
                POLL_TIMEOUT_SECONDS,
                BATCH_LIMIT,
            )
            .await?
        {
            TelegramResult::Ok(updates) => updates,
            TelegramResult::Error {
                status,
                description,
            } => {
                tracing::warn!("getUpdates {integration:?}: {status} {description}");
                return Ok(false);
            }
            TelegramResult::Unavailable => return Ok(false),
        };
        if updates.is_empty() {
            return Ok(true);
        }
        let replies = match self.processed(integration, &updates).await {
            Ok(Some(replies)) => replies,
            Ok(None) => return Ok(false),
            Err(
                err @ (AppError::Domain { .. }
                | AppError::InvalidValue(_)
                | AppError::ConstraintViolation { .. }),
            ) => {
                tracing::warn!(
                    "Обработка пачки Telegram {integration:?} откатилась: {}",
                    err.code()
                );
                return Ok(false);
            }
            Err(err) => return Err(err),
        };
        for reply in replies {
            let sent = self
                .api
                .send_message(
                    &integration.token,
                    &reply.chat_id,
                    &reply.text,
                    reply.markup.as_ref(),
                )
                .await;
            if !matches!(sent, Ok(TelegramResult::Ok(_))) {
                tracing::warn!("Служебный ответ бота {integration:?} не отправлен: {sent:?}");
            }
        }
        Ok(true)
    }

    /// Обрабатывает пачку [updates] в транзакции записи и сдвигает offset. `None` — аренду перехватили, ничего не
    /// записано. Возвращает служебные ответы бота.
    async fn processed(
        &self,
        integration: &PolledIntegration,
        updates: &[TgUpdate],
    ) -> Result<Option<Vec<BotReply>>, AppError> {
        let mut tx = self.db.begin().await?;
        if !holds(&mut tx, integration.id, &self.owner).await? {
            return Ok(None);
        }
        let system = domain::org::system_ctx(&mut tx, integration.org_id).await?;
        let mut replies = Vec::new();
        for update in updates {
            let event = InboundEvent::of(update, LANG);
            replies.extend(
                self.replies(&system, &mut tx, integration.id, event)
                    .await?,
            );
        }
        let next = updates
            .iter()
            .map(|it| it.update_id)
            .max()
            .unwrap_or_default()
            + 1;
        advance(&mut tx, integration.id, &self.owner, next).await?;
        tx.commit().await?;
        Ok(Some(replies))
    }

    /// Записывает событие [event] интеграции [integration_id] и возвращает служебные ответы на него.
    async fn replies(
        &self,
        system: &SystemCtx,
        tx: &mut PgConnection,
        integration_id: ChannelIntegrationId,
        event: InboundEvent,
    ) -> Result<Vec<BotReply>, AppError> {
        let actor: Actor<'_> = system.into();
        Ok(match event {
            InboundEvent::Ignored => Vec::new(),
            InboundEvent::Start(sender) => {
                let chat = upsert_chat(actor, tx, integration_id, &sender, None).await?;
                welcome_if_needed(actor, tx, &chat).await?
            }
            InboundEvent::OwnContact(sender, phone) => {
                upsert_chat(actor, tx, integration_id, &sender, Some(&phone)).await?;
                let text = match inbound::link_chat_by_phone(
                    actor,
                    tx,
                    integration_id,
                    &sender.address,
                    &phone,
                )
                .await?
                {
                    PhoneLinkResult::Linked(_) => bot::LINKED,
                    PhoneLinkResult::NotMatched => bot::PHONE_RECEIVED,
                    PhoneLinkResult::AlreadyLinked => return Ok(Vec::new()),
                };
                vec![BotReply::new(
                    &sender.address,
                    text.get(LANG),
                    Some(TgReplyMarkup::Remove),
                )]
            }
            InboundEvent::ForeignContact(sender) => {
                let chat = upsert_chat(actor, tx, integration_id, &sender, None).await?;
                if needs_phone(actor, tx, &chat).await? {
                    vec![BotReply::new(
                        &sender.address,
                        bot::FOREIGN_CONTACT.get(LANG),
                        Some(share_contact()),
                    )]
                } else {
                    Vec::new()
                }
            }
            InboundEvent::Message(sender, body) => {
                let chat = upsert_chat(actor, tx, integration_id, &sender, None).await?;
                let client = inbound::receive_inbound(
                    actor,
                    tx,
                    integration_id,
                    &sender.address,
                    &body,
                    self.clock.now(),
                )
                .await?;
                match client {
                    None => welcome_if_needed(actor, tx, &chat).await?,
                    Some(_) => Vec::new(),
                }
            }
        })
    }
}

/// Создаёт или обновляет чат собеседника [sender]; [phone] — его собственный номер, если прислан.
async fn upsert_chat(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    sender: &TelegramSender,
    phone: Option<&str>,
) -> Result<ChannelChat, AppError> {
    channels::upsert_chat(
        actor,
        tx,
        integration_id,
        &sender.address,
        &sender.display_name,
        sender.username.as_deref(),
        phone,
    )
    .await
}

/// Приветствие с кнопкой «Поделиться номером», пока у чата [chat] нет ни номера, ни связки.
async fn welcome_if_needed(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    chat: &ChannelChat,
) -> Result<Vec<BotReply>, AppError> {
    Ok(if needs_phone(actor, tx, chat).await? {
        vec![BotReply::new(
            &chat.address,
            bot::WELCOME.get(LANG),
            Some(share_contact()),
        )]
    } else {
        Vec::new()
    })
}

/// Нужно ли просить номер: чат [chat] его не присылал и не привязан к клиенту.
async fn needs_phone(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    chat: &ChannelChat,
) -> Result<bool, AppError> {
    Ok(chat.phone.is_none()
        && channels::client_for(actor, tx, chat.integration_id, &chat.address)
            .await?
            .is_none())
}

/// Клавиатура с кнопкой запроса контакта.
fn share_contact() -> TgReplyMarkup {
    TgReplyMarkup::RequestContact(bot::SHARE_CONTACT_BUTTON.get(LANG).to_owned())
}

/// Захватывает или продлевает аренду интеграции [integration] для [owner] и возвращает offset, с которого опрашивать;
/// `None` — аренду держит другой живой владелец. При смене бота (id из токена) offset прежнего сбрасывается.
async fn acquire(
    tx: &mut PgConnection,
    integration: &PolledIntegration,
    owner: &str,
) -> Result<Option<i64>, AppError> {
    sqlx::query(
        "INSERT INTO telegram_poll_state (integration_id, bot_id)
         VALUES ($1, $2)
         ON CONFLICT (integration_id) DO NOTHING",
    )
    .bind(integration.id)
    .bind(integration.bot_id())
    .execute(&mut *tx)
    .await?;
    Ok(sqlx::query_scalar(
        "UPDATE telegram_poll_state
         SET lease_owner = $1,
             lease_until = now() + make_interval(secs => $2),
             update_offset = CASE WHEN bot_id = $3 THEN update_offset ELSE 0 END,
             bot_id = $3
         WHERE integration_id = $4
           AND (lease_owner IS NULL OR lease_owner = $1 OR lease_until < now())
         RETURNING update_offset",
    )
    .bind(owner)
    .bind(LEASE_SECONDS)
    .bind(integration.bot_id())
    .bind(integration.id)
    .fetch_optional(tx)
    .await?)
}

/// Аренда интеграции [integration_id] всё ещё у [owner]; строка блокируется до конца транзакции, чтобы аренду не
/// перехватили во время записи.
async fn holds(
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    owner: &str,
) -> Result<bool, AppError> {
    let offset: Option<i64> = sqlx::query_scalar(
        "SELECT update_offset
         FROM telegram_poll_state
         WHERE integration_id = $1 AND lease_owner = $2 AND lease_until > now()
         FOR UPDATE",
    )
    .bind(integration_id)
    .bind(owner)
    .fetch_optional(tx)
    .await?;
    Ok(offset.is_some())
}

/// Сдвигает offset интеграции [integration_id] на [offset] и продлевает аренду [owner].
async fn advance(
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    owner: &str,
    offset: i64,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE telegram_poll_state
         SET update_offset = $1, lease_until = now() + make_interval(secs => $2)
         WHERE integration_id = $3 AND lease_owner = $4",
    )
    .bind(offset)
    .bind(LEASE_SECONDS)
    .bind(integration_id)
    .bind(owner)
    .execute(tx)
    .await?;
    Ok(())
}

/// Ответ бота, который отправляется после коммита транзакции обработки.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BotReply {
    /// Адрес чата.
    chat_id: String,
    /// Текст ответа.
    text: String,
    /// Клавиатура; `None` — без изменений.
    markup: Option<TgReplyMarkup>,
}

impl BotReply {
    /// Ответ [text] в чат [chat_id] с клавиатурой [markup].
    fn new(chat_id: &str, text: &str, markup: Option<TgReplyMarkup>) -> Self {
        Self {
            chat_id: chat_id.to_owned(),
            text: text.to_owned(),
            markup,
        }
    }
}

/// Собеседник бота в личном чате.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TelegramSender {
    /// Адрес чата — `chat.id` строкой.
    address: String,
    /// Имя и фамилия в Telegram.
    display_name: String,
    /// Имя пользователя без `@`.
    username: Option<String>,
}

/// Обновление Telegram, сведённое к тому, что нужно приёму входящих.
#[derive(Debug, Clone, PartialEq, Eq)]
enum InboundEvent {
    /// Не сообщение или не личный чат.
    Ignored,
    /// Команда `/start`: только служебный ответ, во входящие не пишется.
    Start(TelegramSender),
    /// Собеседник прислал свой контакт с номером.
    OwnContact(TelegramSender, String),
    /// Собеседник прислал чужой контакт — для привязки не годится.
    ForeignContact(TelegramSender),
    /// Сообщение с текстом (для вложений — заглушка с видом и подписью).
    Message(TelegramSender, String),
}

impl InboundEvent {
    /// Событие обновления [update]; заглушки вложений — на языке [lang].
    fn of(update: &TgUpdate, lang: Lang) -> Self {
        let Some(message) = &update.message else {
            return Self::Ignored;
        };
        let Some(from) = message
            .from
            .as_ref()
            .filter(|_| message.chat.kind == "private")
        else {
            return Self::Ignored;
        };
        let sender = TelegramSender {
            address: message.chat.id.to_string(),
            display_name: [Some(from.first_name.as_str()), from.last_name.as_deref()]
                .into_iter()
                .flatten()
                .filter(|it| !it.chars().all(is_kotlin_whitespace))
                .collect::<Vec<_>>()
                .join(" "),
            username: from.username.clone(),
        };
        match (&message.text, &message.contact) {
            (Some(text), _) if text == "/start" || text.starts_with("/start ") => {
                Self::Start(sender)
            }
            (Some(text), _) => Self::Message(sender, text.clone()),
            (None, Some(contact)) if contact.user_id == Some(from.id) => {
                Self::OwnContact(sender, contact.phone_number.clone())
            }
            (None, Some(_)) => Self::ForeignContact(sender),
            (None, None) => Self::Message(sender, attachment_body(message, lang)),
        }
    }
}

/// Заглушка вложения сообщения [message] с подписью, если она есть.
fn attachment_body(message: &TgMessage, lang: Lang) -> String {
    let kind = if message.photo.is_some() {
        bot::ATTACHMENT_PHOTO
    } else if message.video.is_some() || message.video_note.is_some() {
        bot::ATTACHMENT_VIDEO
    } else if message.voice.is_some() {
        bot::ATTACHMENT_VOICE
    } else if message.audio.is_some() {
        bot::ATTACHMENT_AUDIO
    } else if message.document.is_some() {
        bot::ATTACHMENT_DOCUMENT
    } else if message.sticker.is_some() {
        bot::ATTACHMENT_STICKER
    } else if message.location.is_some() {
        bot::ATTACHMENT_LOCATION
    } else {
        bot::ATTACHMENT_OTHER
    };
    let stub = bot::attachment(lang, kind.get(lang));
    match message
        .caption
        .as_deref()
        .filter(|it| !it.chars().all(is_kotlin_whitespace))
    {
        Some(caption) => format!("{stub} {caption}"),
        None => stub,
    }
}

/// Запущенные опросы супервизора. Живут, пока жив супервизор: сброс [`JoinSet`] их останавливает.
#[derive(Default)]
struct Running {
    /// Опрашиваемая интеграция и ручка её задачи.
    pollers: HashMap<ChannelIntegrationId, (PolledIntegration, AbortHandle)>,
    /// Задачи опросов.
    tasks: JoinSet<()>,
}

/// Супервизор опросов: держит запущенные опросы и сверяет их с включёнными интеграциями.
pub struct Supervisor {
    /// Общие зависимости опросов.
    polling: Arc<TelegramPolling>,
    /// Запущенные опросы.
    running: Mutex<Running>,
}

impl Supervisor {
    /// Супервизор без запущенных опросов.
    pub fn new(polling: Arc<TelegramPolling>) -> Self {
        Self {
            polling,
            running: Mutex::default(),
        }
    }

    /// Одна сверка: опросы, которых нет среди включённых интеграций, чья интеграция изменилась или чья задача
    /// завершилась (паника), останавливаются; недостающие запускаются.
    pub async fn reconcile(&self) -> Result<(), AppError> {
        let desired: HashMap<_, _> = self
            .polling
            .enabled_integrations()
            .await?
            .into_iter()
            .map(|it| (it.id, it))
            .collect();
        let mut running = self.running.lock().map_err(|_| poisoned())?;
        while running.tasks.try_join_next().is_some() {}
        running.pollers.retain(|id, (integration, handle)| {
            let keep = desired.get(id) == Some(integration) && !handle.is_finished();
            if !keep {
                handle.abort();
            }
            keep
        });
        for (id, integration) in desired {
            if !running.pollers.contains_key(&id) {
                let handle = running
                    .tasks
                    .spawn(self.polling.clone().run(integration.clone()));
                running.pollers.insert(id, (integration, handle));
            }
        }
        Ok(())
    }

    /// Опрашиваемые интеграции (для тестов).
    #[cfg(test)]
    fn polled(&self) -> Vec<PolledIntegration> {
        let running = self.running.lock().unwrap();
        let mut polled: Vec<_> = running.pollers.values().map(|it| it.0.clone()).collect();
        polled.sort_by_key(|it| it.id);
        polled
    }
}

/// Ошибка «состояние супервизора повреждено паникой».
fn poisoned() -> AppError {
    AppError::Internal(anyhow::anyhow!("состояние супервизора Telegram повреждено"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use athletica_core::clock::TestClock;
    use athletica_core::enums::ContactType;
    use athletica_core::ids::ClientId;
    use athletica_core::testing::TestDb;
    use domain::testing::MessagingFixture;
    use serde_json::{Value, json};

    use super::*;
    use crate::telegram::tests::{closed_address, stub_with_bodies};

    /// Запросы к заглушке Bot API: путь и тело.
    type Requests = Arc<Mutex<Vec<(String, String)>>>;

    /// Организация с клиентом и Telegram-интеграцией `77:secret`.
    struct Fixture {
        /// База теста.
        db: TestDb,
        /// Клиент организации.
        client: ClientId,
        /// Опрашиваемая интеграция.
        integration: PolledIntegration,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let org_id = db.ctx().await.unwrap().org_id;
            let fixture = MessagingFixture::new(&db.pool);
            let client = fixture.client(org_id, "Пётр").await;
            let id = fixture
                .integration(org_id, &MessagingFixture::telegram("77:secret"), true)
                .await;
            Self {
                db,
                client,
                integration: PolledIntegration {
                    id,
                    org_id,
                    token: "77:secret".into(),
                },
            }
        }

        /// Опрос через Bot API по адресу [url].
        fn polling(&self, url: &str) -> TelegramPolling {
            TelegramPolling::new(
                self.db.pool.clone(),
                Arc::new(TestClock::new()),
                Arc::new(TelegramBotApi::new(&[], url).unwrap()),
            )
        }

        async fn offset(&self) -> Option<i64> {
            sqlx::query_scalar(
                "SELECT update_offset FROM telegram_poll_state WHERE integration_id = $1",
            )
            .bind(self.integration.id)
            .fetch_optional(&self.db.pool)
            .await
            .unwrap()
        }

        async fn strings(&self, sql: &str) -> Vec<String> {
            sqlx::query_scalar(sql)
                .bind(self.integration.id)
                .fetch_all(&self.db.pool)
                .await
                .unwrap()
        }

        /// Тексты неразобранных входящих интеграции.
        async fn unresolved(&self) -> Vec<String> {
            self.strings(
                "SELECT body FROM inbound_receipts WHERE integration_id = $1 AND state = 'UNRESOLVED' ORDER BY received_at",
            )
            .await
        }
    }

    /// Bot API, который на `getUpdates` отдаёт обновления из [updates] с `update_id >= offset`, на `sendMessage` —
    /// сообщение, на прочее — `true`.
    async fn bot_api(updates: Vec<Value>) -> (String, Requests) {
        stub_with_bodies(move |path: &str, body: &str| {
            let answer = if path.ends_with("/getUpdates") {
                let offset = serde_json::from_str::<Value>(body).unwrap()["offset"]
                    .as_i64()
                    .unwrap();
                let pending: Vec<_> = updates
                    .iter()
                    .filter(|it| it["update_id"].as_i64().unwrap() >= offset)
                    .collect();
                json!({"ok": true, "result": pending})
            } else if path.ends_with("/sendMessage") {
                json!({"ok": true, "result": {"message_id": 1, "chat": {"id": 5, "type": "private"}}})
            } else {
                json!({"ok": true, "result": true})
            };
            (200, answer.to_string())
        })
        .await
    }

    /// Тела ответов бота (`sendMessage`).
    fn replies(requests: &Requests) -> Vec<Value> {
        requests
            .lock()
            .unwrap()
            .iter()
            .filter(|it| it.0.ends_with("/sendMessage"))
            .map(|it| serde_json::from_str(&it.1).unwrap())
            .collect()
    }

    /// Обновление [id] личного чата 5 от Петра Иванова с полями сообщения [fields].
    fn private_update(id: i64, fields: Value) -> Value {
        let mut message = json!({
            "message_id": id, "date": 0,
            "from": {"id": 5, "is_bot": false, "first_name": "Пётр", "last_name": "Иванов", "username": "petr"},
            "chat": {"id": 5, "type": "private"},
        });
        message
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        json!({"update_id": id, "message": message})
    }

    #[tokio::test]
    async fn start_gives_welcome_and_own_contact_links_chat() {
        let fx = Fixture::new().await;
        MessagingFixture::new(&fx.db.pool)
            .contact(
                fx.integration.org_id,
                fx.client,
                ContactType::Phone,
                "+79001234567",
            )
            .await;
        let (url, requests) = bot_api(vec![
            private_update(1, json!({"text": "/start"})),
            private_update(2, json!({"text": "Можно записаться?"})),
            private_update(
                3,
                json!({"contact": {"phone_number": "89001234567", "first_name": "Пётр", "user_id": 5}}),
            ),
        ])
        .await;

        assert!(fx.polling(&url).poll_once(&fx.integration).await.unwrap());

        assert_eq!(fx.offset().await, Some(4));
        let inbound: Vec<String> = sqlx::query_scalar(
            "SELECT m.body FROM messages m JOIN conversations c ON c.id = m.conversation_id
             WHERE c.client_id = $1 AND m.direction = 'INBOUND'",
        )
        .bind(fx.client)
        .fetch_all(&fx.db.pool)
        .await
        .unwrap();
        assert_eq!(inbound, ["Можно записаться?"]);
        assert!(fx.unresolved().await.is_empty());
        let bound: ClientId = sqlx::query_scalar(
            "SELECT client_id FROM channel_bindings WHERE integration_id = $1 AND address = '5'",
        )
        .bind(fx.integration.id)
        .fetch_one(&fx.db.pool)
        .await
        .unwrap();
        assert_eq!(bound, fx.client);
        let chat: (String, Option<String>, Option<String>) = sqlx::query_as(
            "SELECT display_name, username, phone FROM channel_chats WHERE integration_id = $1",
        )
        .bind(fx.integration.id)
        .fetch_one(&fx.db.pool)
        .await
        .unwrap();
        assert_eq!(
            chat,
            (
                "Пётр Иванов".into(),
                Some("petr".into()),
                Some("89001234567".into())
            )
        );
        let replies = replies(&requests);
        assert_eq!(replies.len(), 3);
        assert_eq!(
            replies[0],
            json!({
                "chat_id": "5",
                "text": bot::WELCOME.ru,
                "reply_markup": {
                    "keyboard": [[{"text": "Поделиться номером", "request_contact": true}]],
                    "resize_keyboard": true,
                    "one_time_keyboard": true,
                },
            })
        );
        assert_eq!(replies[1]["text"], bot::WELCOME.ru);
        assert_eq!(
            replies[2],
            json!({"chat_id": "5", "text": bot::LINKED.ru, "reply_markup": {"remove_keyboard": true}})
        );
        let paths: Vec<_> = requests
            .lock()
            .unwrap()
            .iter()
            .map(|it| it.0.clone())
            .collect();
        assert_eq!(paths[0], "/bot77:secret/getUpdates");
    }

    #[tokio::test]
    async fn foreign_contact_and_attachments() {
        let fx = Fixture::new().await;
        let (url, requests) = bot_api(vec![
            private_update(
                1,
                json!({"contact": {"phone_number": "+70000000000", "first_name": "Чужой", "user_id": 999}}),
            ),
            private_update(2, json!({"photo": [{"file_id": "f"}], "caption": "смотрите"})),
            private_update(3, json!({"sticker": {"file_id": "s"}, "caption": " \u{1F}"})),
            private_update(4, json!({"poll": {}})),
        ])
        .await;

        assert!(fx.polling(&url).poll_once(&fx.integration).await.unwrap());

        assert_eq!(
            fx.unresolved().await,
            [
                "[вложение: фото] смотрите",
                "[вложение: стикер]",
                "[вложение: прочее]"
            ]
        );
        let texts: Vec<_> = replies(&requests)
            .iter()
            .map(|it| it["text"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            texts,
            [
                bot::FOREIGN_CONTACT.ru,
                bot::WELCOME.ru,
                bot::WELCOME.ru,
                bot::WELCOME.ru
            ]
        );
        assert_eq!(
            fx.strings("SELECT COALESCE(phone, '') FROM channel_chats WHERE integration_id = $1")
                .await,
            [""]
        );
    }

    /// Неличный чат и не-сообщение пропускаются, offset сдвигается; номер, присланный без совпадения, сохраняется,
    /// и бот больше не просит его.
    #[tokio::test]
    async fn group_messages_are_ignored_and_unknown_phone_is_kept() {
        let fx = Fixture::new().await;
        let group = json!({"update_id": 20, "message": {"message_id": 1, "date": 0, "from": {"id": 5, "first_name": "Пётр"},
            "chat": {"id": -100, "type": "group"}, "text": "всем"}});
        let (url, requests) = bot_api(vec![
            group,
            json!({"update_id": 21}),
            private_update(
                22,
                json!({"contact": {"phone_number": "+79005550000", "user_id": 5}}),
            ),
            private_update(23, json!({"text": "Ау"})),
        ])
        .await;

        assert!(fx.polling(&url).poll_once(&fx.integration).await.unwrap());

        assert_eq!(fx.offset().await, Some(24));
        assert_eq!(fx.unresolved().await, ["Ау"]);
        let texts: Vec<_> = replies(&requests)
            .iter()
            .map(|it| it["text"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(texts, [bot::PHONE_RECEIVED.ru]);
    }

    /// Откат транзакции не сдвигает offset, повторная выдача обрабатывается один раз.
    #[tokio::test]
    async fn rolled_back_batch_does_not_move_offset() {
        let fx = Fixture::new().await;
        sqlx::query(
            "ALTER TABLE inbound_receipts ADD CONSTRAINT test_failure CHECK (body <> 'Привет')",
        )
        .execute(&fx.db.pool)
        .await
        .unwrap();
        let (url, requests) = bot_api(vec![private_update(10, json!({"text": "Привет"}))]).await;
        let polling = fx.polling(&url);

        assert!(!polling.poll_once(&fx.integration).await.unwrap());
        assert_eq!(fx.offset().await, Some(0));
        assert!(
            fx.strings("SELECT address FROM channel_chats WHERE integration_id = $1")
                .await
                .is_empty()
        );

        sqlx::query("ALTER TABLE inbound_receipts DROP CONSTRAINT test_failure")
            .execute(&fx.db.pool)
            .await
            .unwrap();
        assert!(polling.poll_once(&fx.integration).await.unwrap());
        assert!(polling.poll_once(&fx.integration).await.unwrap());

        assert_eq!(fx.offset().await, Some(11));
        assert_eq!(fx.unresolved().await, ["Привет"]);
        assert_eq!(replies(&requests).len(), 1);
    }

    /// Чужая живая аренда: опрос не идёт в Bot API, а пачка, полученная до перехвата аренды, ничего не пишет.
    #[tokio::test]
    async fn foreign_lease_blocks_polling_and_writing() {
        let fx = Fixture::new().await;
        sqlx::query(
            "INSERT INTO telegram_poll_state (integration_id, bot_id, lease_owner, lease_until)
             VALUES ($1, '77', 'other', now() + interval '60 seconds')",
        )
        .bind(fx.integration.id)
        .execute(&fx.db.pool)
        .await
        .unwrap();
        let (url, requests) = bot_api(vec![private_update(30, json!({"text": "Привет"}))]).await;
        let polling = fx.polling(&url);

        assert!(!polling.poll_once(&fx.integration).await.unwrap());
        assert!(requests.lock().unwrap().is_empty());

        let update: TgUpdate =
            serde_json::from_value(private_update(30, json!({"text": "Привет"}))).unwrap();
        assert_eq!(
            polling.processed(&fx.integration, &[update]).await.unwrap(),
            None
        );
        assert_eq!(fx.offset().await, Some(0));
        assert!(fx.unresolved().await.is_empty());
    }

    /// Bot API недоступен или отвечает ошибкой — опрос не прошёл, offset на месте.
    #[tokio::test]
    async fn network_and_api_errors_retry_later() {
        let fx = Fixture::new().await;

        assert!(
            !fx.polling(&closed_address().await)
                .poll_once(&fx.integration)
                .await
                .unwrap()
        );
        assert_eq!(fx.offset().await, Some(0));

        let (url, _) = stub_with_bodies(|_: &str, _: &str| {
            (
                409,
                r#"{"ok":false,"error_code":409,"description":"Conflict: webhook is active"}"#
                    .into(),
            )
        })
        .await;
        assert!(!fx.polling(&url).poll_once(&fx.integration).await.unwrap());
        assert_eq!(fx.offset().await, Some(0));
    }

    /// Позицию, записанную Kotlin, Rust продолжает после истечения его аренды; смена бота сбрасывает её.
    #[tokio::test]
    async fn kotlin_poll_state_is_continued_and_reset_for_new_bot() {
        let fx = Fixture::new().await;
        sqlx::query(
            "INSERT INTO telegram_poll_state (integration_id, bot_id, update_offset, lease_owner, lease_until)
             VALUES ($1, '77', 100, 'kotlin-instance', now() - interval '1 second')",
        )
        .bind(fx.integration.id)
        .execute(&fx.db.pool)
        .await
        .unwrap();
        let (url, requests) = bot_api(Vec::new()).await;
        let polling = fx.polling(&url);

        assert!(polling.poll_once(&fx.integration).await.unwrap());
        let new_bot = PolledIntegration {
            token: "66:other".into(),
            ..fx.integration.clone()
        };
        assert!(polling.poll_once(&new_bot).await.unwrap());

        let offsets: Vec<_> = requests
            .lock()
            .unwrap()
            .iter()
            .map(|it| serde_json::from_str::<Value>(&it.1).unwrap())
            .collect();
        assert_eq!(
            offsets,
            [
                json!({"offset": 100, "timeout": 25, "limit": 50, "allowed_updates": ["message"]}),
                json!({"offset": 0, "timeout": 25, "limit": 50, "allowed_updates": ["message"]}),
            ]
        );
        let owner: String = sqlx::query_scalar("SELECT lease_owner FROM telegram_poll_state")
            .fetch_one(&fx.db.pool)
            .await
            .unwrap();
        assert_eq!(owner, polling.owner);
    }

    /// Входящее пишется только в организацию интеграции: совпадение номера с клиентом другой организации чат не
    /// привязывает, её беседы и разбор не затрагиваются.
    #[tokio::test]
    async fn inbound_stays_in_integration_org() {
        let fx = Fixture::new().await;
        let other = fx.db.ctx().await.unwrap().org_id;
        let fixture = MessagingFixture::new(&fx.db.pool);
        let stranger = fixture.client(other, "Чужой").await;
        fixture
            .contact(other, stranger, ContactType::Phone, "+79001234567")
            .await;
        let (url, requests) = bot_api(vec![
            private_update(
                1,
                json!({"contact": {"phone_number": "+79001234567", "user_id": 5}}),
            ),
            private_update(2, json!({"text": "Привет"})),
        ])
        .await;

        assert!(fx.polling(&url).poll_once(&fx.integration).await.unwrap());

        assert_eq!(
            fx.strings("SELECT org_id::text FROM channel_chats WHERE integration_id = $1")
                .await,
            [fx.integration.org_id.to_string()]
        );
        assert_eq!(
            fx.strings("SELECT org_id::text FROM inbound_receipts WHERE integration_id = $1")
                .await,
            [fx.integration.org_id.to_string()]
        );
        let foreign: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM channel_bindings) + (SELECT count(*) FROM messages)
                  + (SELECT count(*) FROM conversations)",
        )
        .fetch_one(&fx.db.pool)
        .await
        .unwrap();
        assert_eq!(foreign, 0);
        assert_eq!(replies(&requests)[0]["text"], bot::PHONE_RECEIVED.ru);
    }

    #[tokio::test]
    async fn supervisor_follows_enabled_integrations() {
        let db = TestDb::new().await.unwrap();
        let org_id = db.ctx().await.unwrap().org_id;
        let fixture = MessagingFixture::new(&db.pool);
        let a = fixture
            .integration(org_id, &MessagingFixture::telegram("1:a"), true)
            .await;
        let b = fixture
            .integration(org_id, &MessagingFixture::telegram("2:b"), false)
            .await;
        fixture
            .integration(org_id, &MessagingFixture::twilio(), true)
            .await;
        let polling = Arc::new(TelegramPolling::new(
            db.pool.clone(),
            Arc::new(TestClock::new()),
            Arc::new(TelegramBotApi::new(&[], &closed_address().await).unwrap()),
        ));
        let supervisor = Supervisor::new(polling);
        let set_enabled = |id: ChannelIntegrationId, enabled: bool| {
            sqlx::query("UPDATE channel_integrations SET enabled = $2 WHERE id = $1")
                .bind(id)
                .bind(enabled)
                .execute(&db.pool)
        };
        let tokens = |supervisor: &Supervisor| -> Vec<String> {
            supervisor.polled().into_iter().map(|it| it.token).collect()
        };

        supervisor.reconcile().await.unwrap();
        assert_eq!(tokens(&supervisor), ["1:a"]);
        let first = supervisor.running.lock().unwrap().pollers[&a].1.clone();

        set_enabled(b, true).await.unwrap();
        supervisor.reconcile().await.unwrap();
        assert_eq!(tokens(&supervisor).len(), 2);

        set_enabled(a, false).await.unwrap();
        sqlx::query("UPDATE channel_integrations SET config = $2::jsonb WHERE id = $1")
            .bind(b)
            .bind(MessagingFixture::telegram("3:new").to_json())
            .execute(&db.pool)
            .await
            .unwrap();
        supervisor.reconcile().await.unwrap();
        assert_eq!(tokens(&supervisor), ["3:new"]);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(first.is_finished());

        sqlx::query("DELETE FROM channel_integrations WHERE id = $1")
            .bind(b)
            .execute(&db.pool)
            .await
            .unwrap();
        supervisor.reconcile().await.unwrap();
        assert!(tokens(&supervisor).is_empty());
    }

    /// Упавшая задача опроса (паника) при следующей сверке запускается заново.
    #[tokio::test]
    async fn supervisor_restarts_crashed_poller() {
        let db = TestDb::new().await.unwrap();
        let org_id = db.ctx().await.unwrap().org_id;
        let id = MessagingFixture::new(&db.pool)
            .integration(org_id, &MessagingFixture::telegram("1:a"), true)
            .await;
        let supervisor = Supervisor::new(Arc::new(TelegramPolling::new(
            db.pool.clone(),
            Arc::new(TestClock::new()),
            Arc::new(TelegramBotApi::new(&[], &closed_address().await).unwrap()),
        )));
        supervisor.reconcile().await.unwrap();
        {
            let mut running = supervisor.running.lock().unwrap();
            let crashed = running.tasks.spawn(async { panic!("опрос упал") });
            let poller = running.pollers.get_mut(&id).unwrap();
            poller.1.abort();
            poller.1 = crashed;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            supervisor.running.lock().unwrap().pollers[&id]
                .1
                .is_finished()
        );

        supervisor.reconcile().await.unwrap();

        assert!(
            !supervisor.running.lock().unwrap().pollers[&id]
                .1
                .is_finished()
        );
        assert_eq!(supervisor.polled().len(), 1);
    }
}
