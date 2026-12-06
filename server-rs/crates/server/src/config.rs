//! Конфигурация из тех же переменных окружения и с теми же значениями по умолчанию, что `application.conf`
//! Kotlin-сервера (design.md, D6). Здесь только то, чем Rust-сервер уже пользуется; разделы добавляют
//! свои переменные вместе с кодом, которому они нужны. Sentry не переносится.

use std::str::FromStr;

use anyhow::Context;
use athletica_core::values::kotlin_trim;
use sqlx::postgres::PgConnectOptions;

/// Секрет JWT по умолчанию — только для разработки.
const DEV_JWT_SECRET: &str = "dev-jwt-secret";
/// Ключи хранилища по умолчанию — только для разработки.
const DEV_STORAGE_ACCESS_KEY: &str = "storage_access_key";
/// Секрет хранилища по умолчанию — только для разработки.
const DEV_STORAGE_SECRET_KEY: &str = "storage_secret_key";

/// Настройки сервера.
#[derive(Debug, Clone)]
pub struct Config {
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
        })
    }

    /// Останавливает запуск вне режима разработки [development], если секрет JWT пуст, короче 32 байт или
    /// остался значением по умолчанию, а ключи хранилища — значениями по умолчанию, как `checkSecrets` в Kotlin.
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
        Ok(())
    }

    /// Включены ли тестовые хуки: токен не пустой и не из одних пробелов, как `isNotBlank()` в Kotlin.
    pub fn test_hooks_enabled(&self) -> bool {
        !kotlin_trim(&self.test_hooks_token).is_empty()
    }

    /// Параметры подключения к базе: JDBC-адрес без префикса `jdbc:` и учётные данные из отдельных переменных.
    pub fn database_options(&self) -> anyhow::Result<PgConnectOptions> {
        let url = self
            .database_url
            .strip_prefix("jdbc:")
            .unwrap_or(&self.database_url);
        Ok(PgConnectOptions::from_str(url)
            .context("POSTGRES_URL — не адрес PostgreSQL")?
            .username(&self.database_user)
            .password(&self.database_password))
    }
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
        ];
        assert!(config(&strong).check_secrets(false).is_ok());
        assert!(config(&strong[..2]).check_secrets(false).is_err());
        assert!(
            config(&[strong[0], strong[2]])
                .check_secrets(false)
                .is_err()
        );
    }

    #[test]
    fn bad_port_is_an_error() {
        assert!(Config::from_lookup(|_| Some("eighty".into())).is_err());
    }
}
