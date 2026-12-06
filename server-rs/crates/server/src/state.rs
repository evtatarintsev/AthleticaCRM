//! Состояние приложения — аналог `Di` (design.md, D6): пул базы, бизнес-часы, проверка токенов.
//! Собирается в `main` и передаётся роутерам как `Arc<AppState>`.

use std::sync::Arc;

use athletica_core::clock::{Clock, SystemClock, TestClock};
use sqlx::PgPool;

use crate::auth::EmployeePresence;
use crate::auth::jwt::JwtVerifier;
use crate::config::Config;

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
    /// Проверка токенов сотрудников и кабинета.
    pub jwt: JwtVerifier,
    /// Учёт последней активности сотрудников.
    pub presence: EmployeePresence,
}

impl AppState {
    /// Состояние по настройкам [config] с пулом [db]: с тестовыми хуками часы — [`TestClock`], иначе системные.
    pub fn new(config: &Config, db: PgPool) -> Self {
        let test_clock = config
            .test_hooks_enabled()
            .then(|| Arc::new(TestClock::new()));
        let clock: Arc<dyn Clock> = match &test_clock {
            Some(clock) => clock.clone(),
            None => Arc::new(SystemClock),
        };
        Self {
            db,
            clock,
            test_hooks_token: test_clock
                .is_some()
                .then(|| config.test_hooks_token.clone()),
            test_clock,
            jwt: JwtVerifier::new(&config.jwt_secret),
            presence: EmployeePresence::default(),
        }
    }
}
