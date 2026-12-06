//! Конфигурация из тех же переменных окружения и с теми же значениями по умолчанию, что `application.conf`
//! Kotlin-сервера (design.md, D6). Здесь только то, чем Rust-сервер уже пользуется; разделы добавляют
//! свои переменные вместе с кодом, которому они нужны. Sentry не переносится.

use std::str::FromStr;

use anyhow::Context;
use athletica_core::values::kotlin_trim;
use sqlx::postgres::PgConnectOptions;

/// Секрет JWT по умолчанию — только для разработки.
const DEV_JWT_SECRET: &str = "dev-jwt-secret";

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
        })
    }

    /// Останавливает запуск вне режима разработки [development], если секрет JWT пуст, короче 32 байт или
    /// остался значением по умолчанию — как `checkSecrets` в Kotlin. Сообщение называет переменную, но не значение.
    pub fn check_secrets(&self, development: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            development || (self.jwt_secret.len() >= 32 && self.jwt_secret != DEV_JWT_SECRET),
            "JWT_SECRET не задан или короче 32 байт"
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
    fn production_requires_strong_jwt_secret() {
        assert!(config(&[]).check_secrets(true).is_ok());
        assert!(config(&[]).check_secrets(false).is_err());
        assert!(
            config(&[("JWT_SECRET", "short")])
                .check_secrets(false)
                .is_err()
        );
        assert!(
            config(&[("JWT_SECRET", &"x".repeat(32))])
                .check_secrets(false)
                .is_ok()
        );
    }

    #[test]
    fn bad_port_is_an_error() {
        assert!(Config::from_lookup(|_| Some("eighty".into())).is_err());
    }
}
