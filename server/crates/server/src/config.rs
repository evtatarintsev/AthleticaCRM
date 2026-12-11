//! Конфигурация из тех же переменных окружения и с теми же значениями по умолчанию, что `application.conf`
//! Kotlin-сервера (design.md, D6). Здесь только то, чем Rust-сервер уже пользуется; разделы добавляют
//! свои переменные вместе с кодом, которому они нужны. Sentry не переносится.

use std::str::FromStr;

use anyhow::Context;
use athletica_core::money::{Currency, Money};
use athletica_core::values::kotlin_trim;
use domain::clientapp::admin::ClientAppConfig;
use rust_decimal::Decimal;
use sqlx::postgres::PgConnectOptions;

/// Секрет JWT по умолчанию — только для разработки.
const DEV_JWT_SECRET: &str = "dev-jwt-secret";
/// Ключи хранилища по умолчанию — только для разработки.
const DEV_STORAGE_ACCESS_KEY: &str = "storage_access_key";
/// Секрет хранилища по умолчанию — только для разработки.
const DEV_STORAGE_SECRET_KEY: &str = "storage_secret_key";
/// Секретный ключ ЮKassa по умолчанию — только для разработки.
const DEV_YOOKASSA_SECRET_KEY: &str = "test_secret_key";
/// Версия условий кабинета — `clientApp.termsVersion`; переменной окружения у неё нет, как в Kotlin.
const TERMS_VERSION: &str = "2026-11-26";

/// Настройки сервера.
#[derive(Debug, Clone)]
pub struct Config {
    /// Путь к Unix-сокету административного прокси. Пустое значение отключает listener.
    pub admin_socket: String,
    /// Точный HTTPS origin административного хоста.
    pub admin_origin: String,
    /// Порт HTTP — `PORT`, по умолчанию 8080.
    pub port: u16,
    /// JDBC-адрес базы — `POSTGRES_URL`, как у Kotlin (`jdbc:postgresql://…`).
    pub database_url: String,
    /// Пользователь базы — `POSTGRES_USER`.
    pub database_user: String,
    /// Пароль базы — `POSTGRES_PASSWORD`.
    pub database_password: String,
    /// Ключ подписи токенов сотрудников и кабинета — `JWT_SECRET`.
    pub jwt_secret: String,
    /// Токен тестовых хуков стенда e2e — `E2E_TEST_HOOKS_TOKEN`; пусто — хуков нет, часы системные.
    pub test_hooks_token: String,
    /// Объектное хранилище файлов (`storage` в `application.conf`).
    pub storage: StorageConfig,
    /// Адрес веб-клиента CRM для ссылок из писем — `CRM_PUBLIC_URL` (`emailVerification.publicUrl`) без `/`
    /// в конце; проверяется, как `EmailVerificationConfig`.
    pub crm_public_url: String,
    /// Демо-режим экземпляра — `DEMO_MODE` (`demo.enabled`), `true` без учёта регистра, как `toBoolean()`.
    pub demo: bool,
    /// Платёжный шлюз ЮKassa (`yookassa` в `application.conf`).
    pub yookassa: YookassaConfig,
    /// Прокси Telegram Bot API — `TELEGRAM_PROXIES` (`telegram.proxies`): URL через запятую; пусто — напрямую.
    pub telegram_proxies: String,
    /// Адрес Telegram Bot API — `TELEGRAM_BOT_API_URL`, по умолчанию `https://api.telegram.org`.
    pub telegram_api_url: String,
    /// Адрес API SMS Aero — `SMSAERO_API_URL`, по умолчанию `https://gate.smsaero.ru/v2`.
    pub smsaero_api_url: String,
    /// Модель ассистента (`assistant` в `application.conf`): `AI_PROVIDER`, `AI_MODEL`, `AI_API_KEY`, `AI_BASE_URL`.
    pub assistant: AiConfig,
    /// Модель распознавания фото (`assistant.recognition`): `AI_RECOGNITION_PROVIDER`, `AI_RECOGNITION_MODEL`,
    /// `AI_RECOGNITION_API_KEY`; адреса у неё, как в Kotlin, нет.
    pub recognition: AiConfig,
    /// SMTP почтового воркера.
    pub smtp: SmtpConfig,
    /// Кабинет клиента (`clientApp` в `application.conf`): адрес для ссылок в приглашениях — `CABINET_PUBLIC_URL`
    /// (по умолчанию `https://clients.athletica.crm`, без проверки, как в Kotlin), порог долга —
    /// `CLIENT_APP_DEBT_THRESHOLD` (рубли, по умолчанию `500`, строго больше нуля), цены входа — себестоимость и
    /// наценка `CLIENT_APP_TELEGRAM_COST` + `CLIENT_APP_TELEGRAM_MARKUP` и `CLIENT_APP_CALL_COST` +
    /// `CLIENT_APP_CALL_MARKUP` (рубли, по умолчанию `0`, не меньше нуля).
    pub client_app: ClientAppConfig,
    /// Telegram Gateway для кодов входа в кабинет (`telegramGateway`).
    pub telegram_gateway: TelegramGatewayConfig,
    /// sms.ru для входа звонком (`smsRu`).
    pub smsru: SmsRuConfig,
}

/// Настройки Telegram Gateway; токен — секрет, в `Debug` не выводится.
#[derive(Clone)]
pub struct TelegramGatewayConfig {
    /// Токен аккаунта платформы — `TELEGRAM_GATEWAY_TOKEN`; пусто — коды в Telegram не отправляются.
    pub token: String,
    /// Адрес API — `TELEGRAM_GATEWAY_API_URL`, по умолчанию `https://gatewayapi.telegram.org`.
    pub api_url: String,
}

impl std::fmt::Debug for TelegramGatewayConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramGatewayConfig")
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

/// Настройки sms.ru; ключ — секрет, в `Debug` не выводится.
#[derive(Clone)]
pub struct SmsRuConfig {
    /// Ключ API платформы — `SMSRU_API_ID`; вне разработки обязателен.
    pub api_id: String,
    /// Адрес API — `SMSRU_API_URL`, по умолчанию `https://sms.ru`.
    pub api_url: String,
}

impl std::fmt::Debug for SmsRuConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsRuConfig")
            .field("api_url", &self.api_url)
            .finish_non_exhaustive()
    }
}

/// Подключение к языковой модели; неполные значения — модель не настроена (`assistant::provider::connect`).
#[derive(Clone, Default)]
pub struct AiConfig {
    /// Провайдер: `openai`, `anthropic`, `openrouter` или `deepseek`.
    pub provider: String,
    /// Идентификатор модели у провайдера.
    pub model: String,
    /// Ключ API — секрет, в `Debug` не выводится.
    pub api_key: String,
    /// Адрес OpenAI-совместимого API для `openai` (без `/v1`); пусто — `https://api.openai.com`.
    pub base_url: String,
}

impl std::fmt::Debug for AiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiConfig")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

/// Настройки ЮKassa. `YOOKASSA_TEST_MODE` не читается: Kotlin хранит его в конфигурации, но нигде не использует.
#[derive(Debug, Clone)]
pub struct YookassaConfig {
    /// Идентификатор магазина — `YOOKASSA_SHOP_ID`, по умолчанию `test_shop_id`.
    pub shop_id: String,
    /// Секретный ключ API — `YOOKASSA_SECRET_KEY`.
    pub secret_key: String,
    /// Адрес возврата пользователя после оплаты — `YOOKASSA_RETURN_URL`.
    pub return_url: String,
    /// Базовый адрес API — `YOOKASSA_API_URL`, по умолчанию `https://api.yookassa.ru/v3`; на стенде e2e — заглушка.
    pub api_url: String,
}

/// Настройки SMTP (`smtp` в `application.conf`); порт и имя отправителя, как у Kotlin, не настраиваются.
#[derive(Debug, Clone)]
pub struct SmtpConfig {
    /// Сервер — `SMTP_HOST`, по умолчанию `smtp.go1.unisender.ru`.
    pub host: String,
    /// Порт — 587.
    pub port: u16,
    /// Логин — `SMTP_USERNAME`.
    pub username: String,
    /// Пароль — `SMTP_PASSWORD`.
    pub password: String,
    /// Адрес отправителя — `SMTP_FROM_ADDRESS`, по умолчанию `robot@tronline.ru`.
    pub from_address: String,
    /// Имя отправителя — `AthleticaCRM`.
    pub from_name: String,
}

/// Настройки S3-хранилища файлов; регион, как у Kotlin, всегда `us-east-1`.
#[derive(Debug, Clone)]
pub struct StorageConfig {
    /// Адрес S3 API для загрузки — `STORAGE_ENDPOINT`, по умолчанию `http://localhost:9000`.
    pub endpoint: String,
    /// Адрес, которым подписываются ссылки для браузера — `STORAGE_PUBLIC_ENDPOINT`, по умолчанию [endpoint].
    pub public_endpoint: String,
    /// Ключ доступа — `STORAGE_ACCESS_KEY`.
    pub access_key: String,
    /// Секрет — `STORAGE_SECRET_KEY`.
    pub secret_key: String,
    /// Бакет — `STORAGE_BUCKET`, по умолчанию `athletica-crm`.
    pub bucket: String,
}

impl Config {
    /// Настройки из переменных окружения процесса.
    pub fn from_env() -> anyhow::Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Настройки из переменных, которые отдаёт [lookup]; заданная пустая переменная, как `${?VAR}` в HOCON,
    /// заменяет значение по умолчанию.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> anyhow::Result<Self> {
        let var = |name: &str, default: &str| lookup(name).unwrap_or_else(|| default.to_owned());
        Ok(Self {
            admin_socket: var("ADMIN_SOCKET", ""),
            admin_origin: var("ADMIN_ORIGIN", ""),
            port: var("PORT", "8080")
                .parse()
                .context("PORT должен быть номером порта")?,
            database_url: var("POSTGRES_URL", "jdbc:postgresql://127.0.0.1:5432/athletica"),
            database_user: var("POSTGRES_USER", "athletica"),
            database_password: var("POSTGRES_PASSWORD", "secret"),
            jwt_secret: var("JWT_SECRET", DEV_JWT_SECRET),
            test_hooks_token: var("E2E_TEST_HOOKS_TOKEN", ""),
            storage: {
                let endpoint = var("STORAGE_ENDPOINT", "http://localhost:9000");
                StorageConfig {
                    public_endpoint: var("STORAGE_PUBLIC_ENDPOINT", &endpoint),
                    endpoint,
                    access_key: var("STORAGE_ACCESS_KEY", DEV_STORAGE_ACCESS_KEY),
                    secret_key: var("STORAGE_SECRET_KEY", DEV_STORAGE_SECRET_KEY),
                    bucket: var("STORAGE_BUCKET", "athletica-crm"),
                }
            },
            crm_public_url: crm_public_url(&var("CRM_PUBLIC_URL", "https://app.athletica.crm"))?,
            demo: var("DEMO_MODE", "false").eq_ignore_ascii_case("true"),
            yookassa: YookassaConfig {
                shop_id: var("YOOKASSA_SHOP_ID", "test_shop_id"),
                secret_key: var("YOOKASSA_SECRET_KEY", DEV_YOOKASSA_SECRET_KEY),
                return_url: var(
                    "YOOKASSA_RETURN_URL",
                    "https://app.athleticacrm.ru/settings/org-balance/complete",
                ),
                api_url: var("YOOKASSA_API_URL", "https://api.yookassa.ru/v3"),
            },
            telegram_proxies: var("TELEGRAM_PROXIES", ""),
            telegram_api_url: var("TELEGRAM_BOT_API_URL", "https://api.telegram.org"),
            smsaero_api_url: var("SMSAERO_API_URL", "https://gate.smsaero.ru/v2"),
            assistant: AiConfig {
                provider: var("AI_PROVIDER", ""),
                model: var("AI_MODEL", ""),
                api_key: var("AI_API_KEY", ""),
                base_url: var("AI_BASE_URL", ""),
            },
            recognition: AiConfig {
                provider: var("AI_RECOGNITION_PROVIDER", ""),
                model: var("AI_RECOGNITION_MODEL", ""),
                api_key: var("AI_RECOGNITION_API_KEY", ""),
                base_url: String::new(),
            },
            smtp: SmtpConfig {
                host: var("SMTP_HOST", "smtp.go1.unisender.ru"),
                port: 587,
                username: var("SMTP_USERNAME", "dev"),
                password: var("SMTP_PASSWORD", "dev"),
                from_address: var("SMTP_FROM_ADDRESS", "robot@tronline.ru"),
                from_name: "AthleticaCRM".to_owned(),
            },
            client_app: ClientAppConfig {
                public_url: var("CABINET_PUBLIC_URL", "https://clients.athletica.crm"),
                debt_threshold: debt_threshold(&var("CLIENT_APP_DEBT_THRESHOLD", "500"))?,
                terms_version: TERMS_VERSION.to_owned(),
                telegram_price: price(
                    &var("CLIENT_APP_TELEGRAM_COST", "0"),
                    &var("CLIENT_APP_TELEGRAM_MARKUP", "0"),
                )?,
                call_price: price(
                    &var("CLIENT_APP_CALL_COST", "0"),
                    &var("CLIENT_APP_CALL_MARKUP", "0"),
                )?,
            },
            telegram_gateway: TelegramGatewayConfig {
                token: var("TELEGRAM_GATEWAY_TOKEN", ""),
                api_url: var(
                    "TELEGRAM_GATEWAY_API_URL",
                    "https://gatewayapi.telegram.org",
                ),
            },
            smsru: SmsRuConfig {
                api_id: var("SMSRU_API_ID", ""),
                api_url: var("SMSRU_API_URL", "https://sms.ru"),
            },
        })
    }

    /// Останавливает запуск вне режима разработки [development], если секрет JWT пуст, короче 32 байт или
    /// остался значением по умолчанию, ключи хранилища — значениями по умолчанию, ключ ЮKassa пуст или по
    /// умолчанию, как `checkSecrets` в Kotlin, или пуст ключ sms.ru, как при сборке `SmsRuCallCheck` в `Di.kt`.
    /// Сообщение называет переменную, но не значение.
    pub fn check_secrets(&self, development: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            development || (self.jwt_secret.len() >= 32 && self.jwt_secret != DEV_JWT_SECRET),
            "JWT_SECRET не задан или короче 32 байт"
        );
        anyhow::ensure!(
            development || self.storage.access_key != DEV_STORAGE_ACCESS_KEY,
            "STORAGE_ACCESS_KEY не задан: ключ хранилища по умолчанию"
        );
        anyhow::ensure!(
            development || self.storage.secret_key != DEV_STORAGE_SECRET_KEY,
            "STORAGE_SECRET_KEY не задан: ключ хранилища по умолчанию"
        );
        let yookassa_key = &self.yookassa.secret_key;
        anyhow::ensure!(
            development
                || (!kotlin_trim(yookassa_key).is_empty()
                    && yookassa_key != DEV_YOOKASSA_SECRET_KEY),
            "YOOKASSA_SECRET_KEY не задан"
        );
        anyhow::ensure!(
            development || !kotlin_trim(&self.smsru.api_id).is_empty(),
            "SMSRU_API_ID не задан: вход звонком в кабинет не будет работать"
        );
        Ok(())
    }

    /// Включены ли тестовые хуки: токен не пустой и не из одних пробелов, как `isNotBlank()` в Kotlin.
    pub fn test_hooks_enabled(&self) -> bool {
        !kotlin_trim(&self.test_hooks_token).is_empty()
    }

    /// Параметры подключения к базе: JDBC-адрес без префикса `jdbc:` и учётные данные из отдельных переменных.
    pub fn database_options(&self) -> anyhow::Result<PgConnectOptions> {
        database_options(
            &self.database_url,
            &self.database_user,
            &self.database_password,
        )
    }
}

/// Параметры подключения к базе по адресу [url] (`POSTGRES_URL`, префикс `jdbc:` необязателен), пользователю
/// [user] и паролю [password]; общие для `serve`.
pub fn database_options(url: &str, user: &str, password: &str) -> anyhow::Result<PgConnectOptions> {
    let url = url.strip_prefix("jdbc:").unwrap_or(url);
    Ok(PgConnectOptions::from_str(url)
        .context("POSTGRES_URL — не адрес PostgreSQL")?
        .username(user)
        .password(password))
}

/// Порог долга кабинета из [value] в рублях (например `500` или `1.50`): точная сумма в копейках, строго больше
/// нуля — при пороге 0 новая организация с балансом 0 не смогла бы включить кабинет, поэтому сервер с таким
/// порогом не стартует, как `VerificationPrices` Kotlin.
fn debt_threshold(value: &str) -> anyhow::Result<Money> {
    let threshold = rub(value).context("CLIENT_APP_DEBT_THRESHOLD")?;
    anyhow::ensure!(
        threshold.is_positive(),
        "clientApp.verification.debtThreshold должен быть больше нуля"
    );
    Ok(threshold)
}

/// Цена подтверждения входа — себестоимость [cost] плюс наценка [markup] в рублях; отрицательная цена
/// останавливает запуск, как `VerificationPrices` Kotlin.
fn price(cost: &str, markup: &str) -> anyhow::Result<Money> {
    let price = rub(cost)? + rub(markup)?;
    anyhow::ensure!(
        !price.is_negative(),
        "Цена подтверждения входа не может быть отрицательной"
    );
    Ok(price)
}

/// Точная сумма в рублях из [value] (например `1.50`) — `rub` в `Di.kt`: не число или дробь мельче копейки
/// останавливают запуск.
fn rub(value: &str) -> anyhow::Result<Money> {
    let rub = Decimal::from_str(kotlin_trim(value)).context("clientApp.verification — не число")?;
    anyhow::ensure!(
        (rub * Decimal::ONE_HUNDRED).fract().is_zero(),
        "clientApp.verification — сумма точнее копейки"
    );
    Money::from_db(rub, Currency::Rub).map_err(|err| anyhow::anyhow!("{err}"))
}

/// Адрес веб-клиента [value] без `/` в конце: абсолютный, без учётных данных, запроса и фрагмента; HTTPS,
/// HTTP — только на localhost, как `EmailVerificationConfig` Kotlin.
fn crm_public_url(value: &str) -> anyhow::Result<String> {
    let url = url::Url::parse(value).context("CRM_PUBLIC_URL — не абсолютный адрес")?;
    let host = url.host_str().unwrap_or_default();
    anyhow::ensure!(
        !host.is_empty()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "CRM_PUBLIC_URL must be an absolute URL without credentials, query or fragment"
    );
    anyhow::ensure!(
        url.scheme() == "https"
            || (url.scheme() == "http" && ["localhost", "127.0.0.1", "[::1]"].contains(&host)),
        "CRM_PUBLIC_URL must use HTTPS (HTTP is allowed only on localhost)"
    );
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn config(vars: &[(&str, &str)]) -> Config {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|name| vars.get(name).cloned()).unwrap()
    }

    #[test]
    fn defaults_match_application_conf() {
        let config = config(&[]);
        assert_eq!(config.port, 8080);
        assert_eq!(config.jwt_secret, "dev-jwt-secret");
        assert!(!config.test_hooks_enabled());
        let db = config.database_options().unwrap();
        assert_eq!(db.get_host(), "127.0.0.1");
        assert_eq!(db.get_port(), 5432);
        assert_eq!(db.get_database(), Some("athletica"));
        assert_eq!(db.get_username(), "athletica");
        assert_eq!(config.storage.endpoint, "http://localhost:9000");
        assert_eq!(config.storage.public_endpoint, "http://localhost:9000");
        assert_eq!(config.storage.access_key, "storage_access_key");
        assert_eq!(config.storage.secret_key, "storage_secret_key");
        assert_eq!(config.storage.bucket, "athletica-crm");
        assert_eq!(config.crm_public_url, "https://app.athletica.crm");
        assert!(!config.demo);
        assert_eq!(config.yookassa.shop_id, "test_shop_id");
        assert_eq!(config.yookassa.secret_key, "test_secret_key");
        assert_eq!(
            config.yookassa.return_url,
            "https://app.athleticacrm.ru/settings/org-balance/complete"
        );
        assert_eq!(config.yookassa.api_url, "https://api.yookassa.ru/v3");
        assert_eq!(config.telegram_proxies, "");
        assert_eq!(config.telegram_api_url, "https://api.telegram.org");
        assert_eq!(config.smsaero_api_url, "https://gate.smsaero.ru/v2");
        assert_eq!(config.assistant.provider, "");
        assert_eq!(config.recognition.model, "");
        assert_eq!(
            config.client_app.public_url,
            "https://clients.athletica.crm"
        );
        assert_eq!(
            config.client_app.debt_threshold,
            Money::new(50_000, Currency::Rub)
        );
        assert_eq!(config.client_app.terms_version, "2026-11-26");
        assert!(config.client_app.telegram_price.is_zero());
        assert!(config.client_app.call_price.is_zero());
        assert_eq!(config.telegram_gateway.token, "");
        assert_eq!(
            config.telegram_gateway.api_url,
            "https://gatewayapi.telegram.org"
        );
        assert_eq!(config.smsru.api_id, "");
        assert_eq!(config.smsru.api_url, "https://sms.ru");
    }

    #[test]
    fn login_prices_are_cost_plus_markup_and_not_negative() {
        let config = config(&[
            ("CLIENT_APP_TELEGRAM_COST", "1.20"),
            ("CLIENT_APP_TELEGRAM_MARKUP", " 0.30 "),
            ("CLIENT_APP_CALL_COST", "2"),
            ("TELEGRAM_GATEWAY_TOKEN", "gateway-secret"),
            ("SMSRU_API_ID", "smsru-secret"),
        ]);
        assert_eq!(
            config.client_app.telegram_price,
            Money::new(150, Currency::Rub)
        );
        assert_eq!(config.client_app.call_price, Money::new(200, Currency::Rub));
        let debug = format!("{config:?}");
        assert!(!debug.contains("gateway-secret") && !debug.contains("smsru-secret"));
        assert!(price("1", "-2").is_err());
        assert!(price("0.001", "0").is_err());
        assert!(price("x", "0").is_err());
    }

    #[test]
    fn debt_threshold_is_exact_and_positive() {
        assert_eq!(
            debt_threshold(" 1.50 ").unwrap(),
            Money::new(150, Currency::Rub)
        );
        for bad in ["0", "-1", "1.005", "abc"] {
            assert!(debt_threshold(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ai_connections_are_read_like_application_conf() {
        let config = config(&[
            ("AI_PROVIDER", "openai"),
            ("AI_MODEL", "e2e"),
            ("AI_API_KEY", "secret-key"),
            ("AI_BASE_URL", "http://wiremock:8080"),
            ("AI_RECOGNITION_PROVIDER", "anthropic"),
            ("AI_RECOGNITION_MODEL", "vision"),
            ("AI_RECOGNITION_API_KEY", "other-key"),
        ]);
        assert_eq!(config.assistant.provider, "openai");
        assert_eq!(config.assistant.model, "e2e");
        assert_eq!(config.assistant.api_key, "secret-key");
        assert_eq!(config.assistant.base_url, "http://wiremock:8080");
        assert_eq!(config.recognition.provider, "anthropic");
        assert_eq!(config.recognition.model, "vision");
        assert_eq!(config.recognition.api_key, "other-key");
        assert_eq!(config.recognition.base_url, "");
        let debug = format!("{config:?}");
        assert!(!debug.contains("secret-key") && !debug.contains("other-key"));
    }

    #[test]
    fn crm_public_url_is_checked_like_kotlin() {
        assert_eq!(
            crm_public_url("https://app.e2e.test/").unwrap(),
            "https://app.e2e.test"
        );
        assert_eq!(
            crm_public_url("http://localhost:5173").unwrap(),
            "http://localhost:5173"
        );
        assert_eq!(
            crm_public_url("http://[::1]:8080/crm/").unwrap(),
            "http://[::1]:8080/crm"
        );
        for bad in [
            "http://app.test",
            "https://user@app.test",
            "https://app.test/?a=1",
            "https://app.test/#x",
            "app.test",
        ] {
            assert!(crm_public_url(bad).is_err(), "{bad}");
        }
        assert!(config(&[("DEMO_MODE", "TRUE")]).demo);
    }

    #[test]
    fn public_storage_endpoint_defaults_to_endpoint() {
        let storage = config(&[("STORAGE_ENDPOINT", "http://rustfs:9000")]).storage;
        assert_eq!(storage.public_endpoint, "http://rustfs:9000");
        let storage = config(&[
            ("STORAGE_ENDPOINT", "http://rustfs:9000"),
            ("STORAGE_PUBLIC_ENDPOINT", "https://minio.example.com"),
            ("STORAGE_BUCKET", "files"),
        ])
        .storage;
        assert_eq!(storage.endpoint, "http://rustfs:9000");
        assert_eq!(storage.public_endpoint, "https://minio.example.com");
        assert_eq!(storage.bucket, "files");
    }

    #[test]
    fn reads_variables_and_jdbc_url() {
        let config = config(&[
            ("PORT", "9090"),
            ("POSTGRES_URL", "jdbc:postgresql://postgres:5432/crm"),
            ("POSTGRES_USER", "crm"),
            ("E2E_TEST_HOOKS_TOKEN", "token"),
        ]);
        assert_eq!(config.port, 9090);
        assert!(config.test_hooks_enabled());
        let db = config.database_options().unwrap();
        assert_eq!(db.get_host(), "postgres");
        assert_eq!(db.get_database(), Some("crm"));
        assert_eq!(db.get_username(), "crm");
    }

    #[test]
    fn blank_hooks_token_disables_hooks() {
        assert!(!config(&[("E2E_TEST_HOOKS_TOKEN", " \t")]).test_hooks_enabled());
    }

    #[test]
    fn production_requires_strong_secrets() {
        assert!(config(&[]).check_secrets(true).is_ok());
        assert!(config(&[]).check_secrets(false).is_err());
        assert!(
            config(&[("JWT_SECRET", "short")])
                .check_secrets(false)
                .is_err()
        );
        let secret = "x".repeat(32);
        let strong = [
            ("JWT_SECRET", secret.as_str()),
            ("STORAGE_ACCESS_KEY", "server"),
            ("STORAGE_SECRET_KEY", "secret"),
            ("SMSRU_API_ID", "smsru"),
            ("YOOKASSA_SECRET_KEY", "live_key"),
        ];
        assert!(config(&strong).check_secrets(false).is_ok());
        assert!(config(&strong[..4]).check_secrets(false).is_err());
        assert!(
            config(&[strong[0], strong[2], strong[3], strong[4]])
                .check_secrets(false)
                .is_err()
        );
        let blank_yookassa = [
            strong[0],
            strong[1],
            strong[2],
            strong[3],
            ("YOOKASSA_SECRET_KEY", " "),
        ];
        assert!(config(&blank_yookassa).check_secrets(false).is_err());
        let blank_smsru = [
            strong[0],
            strong[1],
            strong[2],
            ("SMSRU_API_ID", " "),
            strong[4],
        ];
        assert!(config(&blank_smsru).check_secrets(false).is_err());
    }

    #[test]
    fn bad_port_is_an_error() {
        assert!(Config::from_lookup(|_| Some("eighty".into())).is_err());
    }
}
