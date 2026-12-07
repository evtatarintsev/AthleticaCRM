//! Состояние приложения — аналог `Di` (design.md, D6): пул базы, бизнес-часы, проверка токенов.
//! Собирается в `main` и передаётся роутерам как `Arc<AppState>`.

use std::sync::Arc;

use athletica_core::clock::{Clock, SystemClock, TestClock};
use domain::channels::ChannelConfigVerifier;
use domain::clientapp::admin::ClientAppConfig;
use domain::clientapp::codes::{CallCheck, VerificationCodeSender};
use domain::payments::PaymentGateway;
use domain::storage::FileStorage;
use sqlx::PgPool;

use crate::assistant::AssistantService;
use crate::assistant::imports::recognizer::PhotoRecognizer;
use crate::assistant::provider;
use crate::auth::EmployeePresence;
use crate::auth::jwt::Jwt;
use crate::channels::ProviderChannelConfigVerifier;
use crate::config::Config;
use crate::smsaero::SmsAeroApi;
use crate::smsru::SmsRuCallCheck;
use crate::smtp::SmtpMailbox;
use crate::storage::S3Storage;
use crate::telegram::{TelegramBotApi, TelegramProxy};
use crate::workers::Workers;
use crate::yookassa::YookassaGateway;

/// Зависимости обработчиков запросов.
pub struct AppState {
    /// Пул соединений с базой.
    pub db: PgPool,
    /// Бизнес-часы: всё «сейчас» и «сегодня» продукта.
    pub clock: Arc<dyn Clock>,
    /// Те же часы как [`TestClock`], если включены тестовые хуки стенда e2e.
    pub test_clock: Option<Arc<TestClock>>,
    /// Токен тестовых хуков; `None` — маршрутов `/api/test/…` нет.
    pub test_hooks_token: Option<String>,
    /// Проверка токенов сотрудников и кабинета, выпуск токенов сотрудников.
    pub jwt: Jwt,
    /// Ставить ли cookie с токенами с `Secure` — `secureCookies`: выключено только в режиме разработки по HTTP
    /// (отладочная сборка).
    pub secure_cookies: bool,
    /// Учёт последней активности сотрудников.
    pub presence: EmployeePresence,
    /// Объектное хранилище файлов.
    pub storage: Arc<dyn FileStorage>,
    /// Адрес веб-клиента CRM для ссылок из писем, без `/` в конце.
    pub crm_public_url: String,
    /// Демо-режим экземпляра.
    pub demo: bool,
    /// Платёжный шлюз пополнения баланса организации (ЮKassa).
    pub payment_gateway: Arc<dyn PaymentGateway>,
    /// Проверка настроек каналов связи у провайдеров (Telegram Bot API, SMS Aero).
    pub channel_verifier: Arc<dyn ChannelConfigVerifier>,
    /// LLM-ассистент: модель `AI_*`, распознавание фото `AI_RECOGNITION_*`, справка.
    pub assistant: Arc<AssistantService>,
    /// Настройки кабинета клиента: адрес для приглашений, версия условий, цены входа и порог долга.
    pub client_app: ClientAppConfig,
    /// Доставка кодов входа в кабинет: Telegram Gateway, в отладочной сборке — журнал.
    pub code_sender: Arc<dyn VerificationCodeSender>,
    /// Вход в кабинет звонком (sms.ru).
    pub call_check: Arc<dyn CallCheck>,
    /// Фоновые воркеры: их циклы `serve` пока не запускает (решение 20), хуки `drain` и `jobs/run` — работают.
    pub workers: Arc<Workers>,
}

impl AppState {
    /// Состояние по настройкам [config] с пулом [db]: с тестовыми хуками часы — [`TestClock`], иначе системные.
    /// Негодный `TELEGRAM_PROXIES` — ошибка запуска, как в Kotlin; настройки SMTP проверяются при отправке письма. Хранилище не опрашивается: бакет проверяет `serve` ([`FileStorage::ensure_bucket`]).
    pub fn new(config: &Config, db: PgPool) -> anyhow::Result<Self> {
        let test_clock = config
            .test_hooks_enabled()
            .then(|| Arc::new(TestClock::new()));
        let clock: Arc<dyn Clock> = match &test_clock {
            Some(clock) => clock.clone(),
            None => Arc::new(SystemClock),
        };
        let storage: Arc<dyn FileStorage> = Arc::new(S3Storage::new(&config.storage)?);
        let telegram_proxies = TelegramProxy::parse_list(&config.telegram_proxies)?;
        #[cfg(debug_assertions)]
        let code_sender: Arc<dyn VerificationCodeSender> =
            Arc::new(crate::telegram_gateway::LoggingCodeSender);
        #[cfg(not(debug_assertions))]
        let code_sender: Arc<dyn VerificationCodeSender> =
            Arc::new(crate::telegram_gateway::TelegramGatewaySender::new(
                &telegram_proxies,
                &config.telegram_gateway.api_url,
                &config.telegram_gateway.token,
            )?);
        let recognizer = provider::connect(&config.recognition, "assistant.recognition")?
            .map(|model| PhotoRecognizer::new(model, &config.recognition.provider));
        let assistant = Arc::new(AssistantService::new(
            db.clone(),
            clock.clone(),
            provider::connect(&config.assistant, "assistant")?,
            recognizer,
            storage.clone(),
        )?);
        let telegram_proxies = TelegramProxy::parse_list(&config.telegram_proxies)?;
        let workers = Arc::new(
            Workers::new(db.clone(), Arc::new(SmtpMailbox::new(config.smtp.clone())))
                .with_messaging(
                    clock.clone(),
                    Arc::new(TelegramBotApi::new(
                        &telegram_proxies,
                        &config.telegram_api_url,
                    )?),
                    SmsAeroApi::new(&config.smsaero_api_url)?,
                ),
        );
        Ok(Self {
            db,
            clock,
            test_hooks_token: test_clock
                .is_some()
                .then(|| config.test_hooks_token.clone()),
            test_clock,
            jwt: Jwt::new(&config.jwt_secret),
            secure_cookies: !cfg!(debug_assertions),
            presence: EmployeePresence::default(),
            storage,
            crm_public_url: config.crm_public_url.clone(),
            demo: config.demo,
            payment_gateway: Arc::new(YookassaGateway::new(&config.yookassa)?),
            channel_verifier: Arc::new(ProviderChannelConfigVerifier {
                telegram: TelegramBotApi::new(&telegram_proxies, &config.telegram_api_url)?,
                sms_aero: SmsAeroApi::new(&config.smsaero_api_url)?,
            }),
            assistant,
            client_app: config.client_app.clone(),
            code_sender,
            call_check: Arc::new(SmsRuCallCheck::new(
                &config.smsru.api_id,
                &config.smsru.api_url,
            )?),
            workers,
        })
    }
}
