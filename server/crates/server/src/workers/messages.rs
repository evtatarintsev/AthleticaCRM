//! Отправка исходящих сообщений в каналы — аналог `MessageDispatcher` и транспортов провайдеров
//! (`ProviderChannelTransports`, `TelegramBotTransport`, `SmsAeroSmsTransport`, заглушки SMSC и Twilio).
//!
//! Проход берёт до [`BATCH_SIZE`] доставок `PENDING` по включённым интеграциям и каждую в своей транзакции
//! захватывает, отправляет и фиксирует переход: блокировка строки не даёт другому обработчику отправить её повторно.
//! Временная ошибка повторяется на следующих проходах, на [`MAX_RETRIES`]-й попытке доставка уходит в `FAILED`.

use std::sync::Arc;

use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::DeliveryId;
use athletica_core::messaging::ChannelConfig;
use domain::client_contacts::PhoneDigits;
use domain::deliveries::{self, DeliveryError, SendResult};
use i18n::Lang;
use i18n::messaging::{
    SMS_AERO_AUTH_INVALID, SMS_AERO_IP_FORBIDDEN, SMS_AERO_NO_FUNDS, SMS_AERO_NO_RESPONSE,
    SMS_AERO_UNAVAILABLE, sms_aero_rejected,
};
use sqlx::PgPool;

use crate::smsaero::{SmsAeroApi, SmsAeroCredentials, SmsAeroResult};
use crate::telegram::{TelegramBotApi, TelegramResult, TgMessage};

/// Сколько доставок выбирается за проход.
const BATCH_SIZE: i64 = 20;
/// Предел попыток при временных ошибках.
const MAX_RETRIES: i32 = 5;
// shortcut: транспорт работает вне запроса и не знает языка организации — причины по-русски, как в Kotlin; перейти на язык организации, когда он появится в настройках
/// Язык причин отказа SMS Aero.
const LANG: Lang = Lang::Ru;

/// Диспетчер исходящих доставок.
pub struct MessageDispatcher {
    /// Бизнес-часы: момент отправки.
    clock: Arc<dyn Clock>,
    /// Bot API для Telegram-ботов.
    telegram: Arc<TelegramBotApi>,
    /// API SMS Aero.
    sms_aero: SmsAeroApi,
}

impl MessageDispatcher {
    /// Диспетчер с часами [clock], отправляющий через [telegram] и [sms_aero].
    pub fn new(clock: Arc<dyn Clock>, telegram: Arc<TelegramBotApi>, sms_aero: SmsAeroApi) -> Self {
        Self {
            clock,
            telegram,
            sms_aero,
        }
    }

    /// Обрабатывает одну порцию доставок и возвращает её размер.
    pub async fn poll_once(&self, db: &PgPool) -> Result<usize, AppError> {
        let pending = deliveries::pending(&mut *db.acquire().await?, BATCH_SIZE).await?;
        for id in &pending {
            self.dispatch(db, *id).await?;
        }
        Ok(pending.len())
    }

    /// Захватывает доставку [id], отправляет и фиксирует переход в одной транзакции.
    async fn dispatch(&self, db: &PgPool, id: DeliveryId) -> Result<(), AppError> {
        let mut tx = db.begin().await?;
        let Some(delivery) = deliveries::claim(&mut tx, id).await? else {
            return Ok(());
        };
        let result = self
            .send(
                &delivery.config,
                &delivery.recipient_address,
                &delivery.body,
            )
            .await?;
        let transition = delivery.next(result, MAX_RETRIES);
        deliveries::settle(&mut tx, id, &transition, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Отправляет текст [body] на адрес [address] транспортом провайдера из [config].
    async fn send(
        &self,
        config: &ChannelConfig,
        address: &str,
        body: &str,
    ) -> Result<SendResult, AppError> {
        Ok(match config {
            ChannelConfig::TelegramBot { bot_token, .. } => telegram_result(
                self.telegram
                    .send_message(bot_token, address, body, None)
                    .await?,
            ),
            ChannelConfig::SmsAeroSms {
                email,
                api_key,
                sign,
            } => {
                let credentials = SmsAeroCredentials { email, api_key };
                self.send_sms_aero(&credentials, sign, address, body).await
            }
            ChannelConfig::SmscSms { login, .. } => {
                tracing::info!("STUB[smsc_sms login={login}] -> {address}: {body}");
                stub_sent()
            }
            ChannelConfig::TwilioSms { from, .. } => {
                tracing::info!("STUB[twilio_sms from={from}] -> {address}: {body}");
                stub_sent()
            }
        })
    }

    /// SMS через SMS Aero: отказ — окончательный, недоступность — временная, таймаут без ответа — окончательный
    /// (SMS могло уйти, повтор отправил бы платный дубль). В журнал — код, причина и 4 последние цифры номера.
    async fn send_sms_aero(
        &self,
        credentials: &SmsAeroCredentials<'_>,
        sign: &str,
        address: &str,
        body: &str,
    ) -> SendResult {
        let number = PhoneDigits::from(address);
        let result = match &number {
            None => SendResult::Permanent(DeliveryError::new(
                "SMS_AERO_REJECTED",
                sms_aero_rejected(LANG, "invalid number"),
            )),
            Some(number) => {
                match self
                    .sms_aero
                    .send(credentials, number.as_str(), body, sign)
                    .await
                {
                    SmsAeroResult::Ok(id) => SendResult::Sent(id),
                    SmsAeroResult::Error { status, message } => {
                        SendResult::Permanent(sms_aero_rejection(status, &message))
                    }
                    SmsAeroResult::Unavailable => SendResult::Transient(DeliveryError::new(
                        "SMS_AERO_UNAVAILABLE",
                        SMS_AERO_UNAVAILABLE.get(LANG),
                    )),
                    SmsAeroResult::NoResponse => SendResult::Permanent(DeliveryError::new(
                        "SMS_AERO_NO_RESPONSE",
                        SMS_AERO_NO_RESPONSE.get(LANG),
                    )),
                }
            }
        };
        if !matches!(result, SendResult::Sent(_)) {
            let digits = number.as_ref().map_or(address, PhoneDigits::as_str);
            let tail: String = digits
                .chars()
                .skip(digits.chars().count().saturating_sub(4))
                .collect();
            tracing::warn!("SMS Aero [{}] -> …{tail}: {result:?}", credentials.email);
        }
        result
    }
}

/// Отказ SMS Aero со статусом [status] и причиной [message]: все отказы окончательные.
fn sms_aero_rejection(status: u16, message: &str) -> DeliveryError {
    match status {
        402 => DeliveryError::new("SMS_AERO_NO_FUNDS", SMS_AERO_NO_FUNDS.get(LANG)),
        404 => DeliveryError::new("SMS_AERO_IP_FORBIDDEN", SMS_AERO_IP_FORBIDDEN.get(LANG)),
        401 | 403 => DeliveryError::new("SMS_AERO_AUTH_INVALID", SMS_AERO_AUTH_INVALID.get(LANG)),
        _ => DeliveryError::new("SMS_AERO_REJECTED", sms_aero_rejected(LANG, message)),
    }
}

/// Ответ Bot API на отправку в терминах диспетчера: 429 и 5xx — повторить, 403 — бот заблокирован, 400 «chat not
/// found» — чата нет, прочее — окончательный отказ.
fn telegram_result(result: TelegramResult<TgMessage>) -> SendResult {
    match result {
        TelegramResult::Ok(message) => SendResult::Sent(message.message_id.to_string()),
        TelegramResult::Unavailable => SendResult::Transient(DeliveryError::new(
            "TELEGRAM_UNAVAILABLE",
            "Bot API недоступен ни через один прокси",
        )),
        TelegramResult::Error {
            status,
            description,
        } => {
            if status == 429 || status >= 500 {
                SendResult::Transient(DeliveryError::new(
                    format!("TELEGRAM_{status}"),
                    description,
                ))
            } else if status == 403 {
                SendResult::Permanent(DeliveryError::new("BOT_BLOCKED", description))
            } else if status == 400 && description.to_lowercase().contains("chat not found") {
                SendResult::Permanent(DeliveryError::new("CHAT_NOT_FOUND", description))
            } else {
                SendResult::Permanent(DeliveryError::new(
                    format!("TELEGRAM_{status}"),
                    description,
                ))
            }
        }
    }
}

/// Успех заглушки провайдера: случайный идентификатор `stub-…`.
fn stub_sent() -> SendResult {
    SendResult::Sent(format!("stub-{}", uuid::Uuid::now_v7()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use athletica_core::auth::EmployeeCtx;
    use athletica_core::clock::TestClock;
    use athletica_core::ids::{ChannelIntegrationId, ClientId, ConversationId, MessageId};
    use athletica_core::testing::TestDb;
    use domain::testing::MessagingFixture;
    use jiff::Timestamp;
    use serde_json::{Value, json};

    use super::*;
    use crate::telegram::tests::{closed_address, stub_with_bodies};
    use crate::workers::Workers;
    use crate::workers::testing::StubMailbox;

    /// Строка доставки: состояние, попытки, код ошибки, ссылка провайдера.
    type Row = (String, i32, Option<String>, Option<String>);

    /// Строка доставки из ожидаемых значений.
    fn expected(state: &str, attempts: i32, code: Option<&str>, reference: Option<&str>) -> Row {
        (
            state.into(),
            attempts,
            code.map(Into::into),
            reference.map(Into::into),
        )
    }

    /// Ставит сообщение «Привет» клиенту [client] в доставку через [integration] на адрес [address] — те же строки,
    /// что пишет отправка сообщения.
    async fn queue(
        db: &TestDb,
        ctx: &EmployeeCtx,
        client: ClientId,
        integration: ChannelIntegrationId,
        address: &str,
    ) -> DeliveryId {
        let conversation: ConversationId = sqlx::query_scalar(
            "INSERT INTO conversations (id, org_id, client_id) VALUES ($1, $2, $3)
             ON CONFLICT (org_id, client_id) DO UPDATE SET client_id = excluded.client_id
             RETURNING id",
        )
        .bind(ConversationId::generate())
        .bind(ctx.org_id)
        .bind(client)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        let message = MessageId::generate();
        sqlx::query(
            "INSERT INTO messages (id, org_id, conversation_id, direction, body, author_kind)
             VALUES ($1, $2, $3, 'OUTBOUND', 'Привет', 'SYSTEM')",
        )
        .bind(message)
        .bind(ctx.org_id)
        .bind(conversation)
        .execute(&db.pool)
        .await
        .unwrap();
        let id = DeliveryId::generate();
        sqlx::query(
            "INSERT INTO message_deliveries (id, org_id, message_id, channel_integration_id, recipient_address)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(message)
        .bind(integration)
        .bind(address)
        .execute(&db.pool)
        .await
        .unwrap();
        id
    }

    /// Строка доставки [id].
    async fn row(db: &TestDb, id: DeliveryId) -> Row {
        sqlx::query_as(
            "SELECT state, attempts, error_code, provider_message_ref FROM message_deliveries WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
    }

    /// Диспетчер с Bot API по адресу [telegram] и SMS Aero по адресу [sms_aero].
    fn dispatcher(telegram: &str, sms_aero: &str) -> MessageDispatcher {
        MessageDispatcher::new(
            Arc::new(TestClock::new()),
            Arc::new(TelegramBotApi::new(&[], telegram).unwrap()),
            SmsAeroApi::new(sms_aero).unwrap(),
        )
    }

    /// Bot API, отвечающий на `sendMessage` по адресу чата: `429`, `500`, `403`, `gone` (400 chat not found) и
    /// `bad` (400) — ошибкой, остальным — сообщением 42. Запросы — в возвращаемом списке.
    async fn bot_api() -> (String, Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        stub_with_bodies(|_: &str, body: &str| {
            let chat = serde_json::from_str::<Value>(body).unwrap()["chat_id"]
                .as_str()
                .unwrap()
                .to_owned();
            let error = |code: u16, description: &str| {
                (
                    code,
                    format!(r#"{{"ok":false,"error_code":{code},"description":"{description}"}}"#),
                )
            };
            match chat.as_str() {
                "429" => error(429, "Too Many Requests"),
                "500" => error(500, "Internal"),
                "403" => error(403, "Forbidden: bot was blocked by the user"),
                "gone" => error(400, "Bad Request: chat not found"),
                "bad" => error(400, "Bad Request: message is too long"),
                _ => (
                    200,
                    r#"{"ok":true,"result":{"message_id":42,"date":0,"chat":{"id":5,"type":"private"}}}"#
                        .into(),
                ),
            }
        })
        .await
    }

    /// Строки, записанные Kotlin (эталон `outbound.json`, его же доставляет Kotlin `MessageDispatcher` в
    /// `RustOutboxRowsTest`), Rust отправляет: текст из `messages.body`, адрес из доставки, момент — по часам.
    #[tokio::test]
    async fn kotlin_outbox_rows_are_sent() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let integration = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let golden: Value = serde_json::from_str(include_str!(
            "../../../domain/testdata/messaging/outbound.json"
        ))
        .unwrap();
        let mut text = golden.to_string();
        for (name, actual) in [
            ("org", ctx.org_id.to_string()),
            ("employee", ctx.employee.id.to_string()),
            ("integration", integration.to_string()),
        ] {
            text = text.replace(golden["ids"][name].as_str().unwrap(), &actual);
        }
        let rows: Value = serde_json::from_str(&text).unwrap();
        sqlx::query(
            "INSERT INTO conversations (id, org_id, client_id) VALUES ($1::text::uuid, $2, $3)",
        )
        .bind(rows["ids"]["conversation"].as_str().unwrap())
        .bind(ctx.org_id)
        .bind(client)
        .execute(&db.pool)
        .await
        .unwrap();
        for table in ["messages", "message_deliveries"] {
            sqlx::query(&format!(
                "INSERT INTO {table} SELECT * FROM jsonb_populate_record(NULL::{table}, $1)"
            ))
            .bind(&rows[table])
            .execute(&db.pool)
            .await
            .unwrap();
        }
        let (url, requests) = bot_api().await;

        assert_eq!(
            dispatcher(&url, "http://sms.invalid")
                .poll_once(&db.pool)
                .await
                .unwrap(),
            1
        );

        let (state, sent_at, reference): (String, jiff_sqlx::Timestamp, String) =
            sqlx::query_as("SELECT state, sent_at, provider_message_ref FROM message_deliveries")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!((state.as_str(), reference.as_str()), ("SENT", "42"));
        assert!(sent_at.to_jiff() > "2026-01-01T00:00:00Z".parse::<Timestamp>().unwrap());
        let (path, body) = requests.lock().unwrap()[0].clone();
        assert_eq!(path, "/bot1:t/sendMessage");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap(),
            json!({"chat_id": "+79990001122", "text": "Привет"})
        );
    }

    #[tokio::test]
    async fn telegram_answers_become_retries_and_failures() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let disabled = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("2:t"), false)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let mut ids = Vec::new();
        for address in ["ok", "429", "500", "403", "gone", "bad"] {
            ids.push(queue(&db, &ctx, client, bot, address).await);
        }
        let waiting = queue(&db, &ctx, client, disabled, "ok").await;
        let (url, _) = bot_api().await;

        assert_eq!(
            dispatcher(&url, "http://sms.invalid")
                .poll_once(&db.pool)
                .await
                .unwrap(),
            6
        );

        let mut rows = Vec::new();
        for id in &ids {
            rows.push(row(&db, *id).await);
        }
        assert_eq!(
            rows,
            [
                expected("SENT", 0, None, Some("42")),
                expected("PENDING", 1, Some("TELEGRAM_429"), None),
                expected("PENDING", 1, Some("TELEGRAM_500"), None),
                expected("FAILED", 0, Some("BOT_BLOCKED"), None),
                expected("FAILED", 0, Some("CHAT_NOT_FOUND"), None),
                expected("FAILED", 0, Some("TELEGRAM_400"), None),
            ]
        );
        assert_eq!(row(&db, waiting).await, expected("PENDING", 0, None, None));
    }

    /// Недоступный Bot API — временная ошибка; на пятой попытке доставка уходит в `FAILED`.
    #[tokio::test]
    async fn retries_are_exhausted_and_network_errors_are_transient() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let id = queue(&db, &ctx, client, bot, "5").await;
        let dispatcher = dispatcher(&closed_address().await, "http://sms.invalid");

        for attempt in 1..MAX_RETRIES {
            dispatcher.poll_once(&db.pool).await.unwrap();
            assert_eq!(
                row(&db, id).await,
                expected("PENDING", attempt, Some("TELEGRAM_UNAVAILABLE"), None)
            );
        }
        dispatcher.poll_once(&db.pool).await.unwrap();
        assert_eq!(
            row(&db, id).await,
            expected(
                "FAILED",
                MAX_RETRIES - 1,
                Some("TELEGRAM_UNAVAILABLE"),
                None
            )
        );
        assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn sms_goes_through_sms_aero_or_stub() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let aero = |email: &str| ChannelConfig::SmsAeroSms {
            email: email.into(),
            api_key: "key".into(),
            sign: "Club".into(),
        };
        let ok = fixture.integration(ctx.org_id, &aero("ok@x"), true).await;
        let poor = fixture.integration(ctx.org_id, &aero("poor@x"), true).await;
        let twilio = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let sent = queue(&db, &ctx, client, ok, "8 (900) 123-45-67").await;
        let invalid = queue(&db, &ctx, client, ok, "нет номера").await;
        let no_funds = queue(&db, &ctx, client, poor, "+79001234567").await;
        let stubbed = queue(&db, &ctx, client, twilio, "+79001234567").await;
        let (url, requests) = stub_with_bodies(|_: &str, _: &str| {
            (
                402,
                r#"{"success":false,"data":null,"message":"no money"}"#.into(),
            )
        })
        .await;
        let (ok_url, ok_requests) = stub_with_bodies(|_: &str, _: &str| {
            (
                200,
                r#"{"success":true,"data":{"id":777},"message":null}"#.into(),
            )
        })
        .await;
        sqlx::query("UPDATE channel_integrations SET enabled = false WHERE id = $1")
            .bind(poor)
            .execute(&db.pool)
            .await
            .unwrap();

        dispatcher("http://tg.invalid", &ok_url)
            .poll_once(&db.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE channel_integrations SET enabled = true WHERE id = $1")
            .bind(poor)
            .execute(&db.pool)
            .await
            .unwrap();
        dispatcher("http://tg.invalid", &url)
            .poll_once(&db.pool)
            .await
            .unwrap();

        assert_eq!(row(&db, sent).await, expected("SENT", 0, None, Some("777")));
        assert_eq!(
            row(&db, invalid).await,
            expected("FAILED", 0, Some("SMS_AERO_REJECTED"), None)
        );
        assert_eq!(
            row(&db, no_funds).await,
            expected("FAILED", 0, Some("SMS_AERO_NO_FUNDS"), None)
        );
        let stubbed = row(&db, stubbed).await;
        assert_eq!(stubbed.0, "SENT");
        assert!(stubbed.3.unwrap().starts_with("stub-"));
        let ok_requests = ok_requests.lock().unwrap().clone();
        assert_eq!(ok_requests.len(), 1);
        assert_eq!(ok_requests[0].0, "/sms/send");
        assert_eq!(
            serde_json::from_str::<Value>(&ok_requests[0].1).unwrap(),
            json!({"number": "79001234567", "text": "Привет", "sign": "Club"})
        );
        assert_eq!(requests.lock().unwrap().len(), 1);
    }

    /// Таймаут после отправки — окончательный отказ без повтора: SMS могло уйти. Отказы SMS Aero сводятся к кодам по
    /// статусу.
    #[tokio::test]
    async fn sms_aero_timeout_is_not_retried() {
        let codes: Vec<_> = [402, 404, 401, 403, 400]
            .map(|status| sms_aero_rejection(status, "причина").code)
            .into();
        assert_eq!(
            codes,
            [
                "SMS_AERO_NO_FUNDS",
                "SMS_AERO_IP_FORBIDDEN",
                "SMS_AERO_AUTH_INVALID",
                "SMS_AERO_AUTH_INVALID",
                "SMS_AERO_REJECTED"
            ]
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let mut held = Vec::new();
            loop {
                held.push(listener.accept().await.unwrap());
            }
        });
        let api = SmsAeroApi::new(&format!("http://{address}")).unwrap();
        let credentials = SmsAeroCredentials {
            email: "e",
            api_key: "k",
        };
        assert_eq!(
            api.send(&credentials, "79001234567", "t", "s").await,
            SmsAeroResult::NoResponse
        );
    }

    /// Доставку, которую держит другой обработчик, проход пропускает.
    #[tokio::test]
    async fn claimed_delivery_is_skipped() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let id = queue(&db, &ctx, client, bot, "5").await;
        let (url, requests) = bot_api().await;
        let mut other = db.pool.begin().await.unwrap();
        assert!(deliveries::claim(&mut other, id).await.unwrap().is_some());

        assert_eq!(
            dispatcher(&url, "http://sms.invalid")
                .poll_once(&db.pool)
                .await
                .unwrap(),
            1
        );

        assert!(requests.lock().unwrap().is_empty());
        drop(other);
        assert_eq!(row(&db, id).await, expected("PENDING", 0, None, None));
    }

    /// `drain` дожимает сообщения в каналы больше одной порции; запущенные воркеры отправляют их сами и опрашивают
    /// включённого бота.
    #[tokio::test]
    async fn drain_and_started_workers_send_messages_and_poll_bot() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        for _ in 0..25 {
            queue(&db, &ctx, client, bot, "5").await;
        }
        let (url, requests) = stub_with_bodies(|path: &str, _: &str| {
            if path.ends_with("/sendMessage") {
                (
                    200,
                    r#"{"ok":true,"result":{"message_id":1,"chat":{"id":5,"type":"private"}}}"#
                        .into(),
                )
            } else if path.ends_with("/getUpdates") {
                (
                    409,
                    r#"{"ok":false,"error_code":409,"description":"Conflict"}"#.into(),
                )
            } else {
                (200, r#"{"ok":true,"result":true}"#.into())
            }
        })
        .await;
        let workers = Arc::new(
            Workers::new(
                db.pool.clone(),
                Arc::new(TestClock::new()),
                Arc::new(StubMailbox::default()),
            )
            .with_messaging(
                Arc::new(TestClock::new()),
                Arc::new(TelegramBotApi::new(&[], &url).unwrap()),
                SmsAeroApi::new("http://sms.invalid").unwrap(),
            ),
        );
        let sent = || {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM message_deliveries WHERE state = 'SENT'",
            )
            .fetch_one(&db.pool)
        };

        workers.drain().await.unwrap();
        assert_eq!(sent().await.unwrap(), 25);

        queue(&db, &ctx, client, bot, "5").await;
        let _set = workers.start(false);
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert_eq!(sent().await.unwrap(), 26);
        let paths: Vec<_> = requests
            .lock()
            .unwrap()
            .iter()
            .map(|it| it.0.clone())
            .collect();
        assert!(paths.contains(&"/bot1:t/deleteWebhook".to_owned()));
        assert!(paths.contains(&"/bot1:t/getUpdates".to_owned()));
    }
}
