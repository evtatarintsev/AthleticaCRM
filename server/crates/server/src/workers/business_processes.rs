//! Фоновое исполнение готовых узлов и обработка исходов SMTP.

use std::sync::Arc;
use std::time::Duration;

use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use domain::business_processes::runs;
use sqlx::PgPool;
use tokio::sync::Mutex;

use super::mail::EmailDispatcher;

/// Пауза между проверками готовности узла и подтверждения SMTP.
pub(super) const PAUSE: Duration = Duration::from_secs(1);

/// Очередь шагов бизнес-процессов на экземпляр сервера.
pub(super) struct ProcessExecutor {
    /// Предметное время действий и истории.
    clock: Arc<dyn Clock>,
    /// Позволяет drain дождаться результата уже захваченного узла.
    poll_lock: Mutex<()>,
}

impl ProcessExecutor {
    /// Подключает часы предметных действий и истории.
    pub(super) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            poll_lock: Mutex::new(()),
        }
    }

    /// Проверяет письма и готовые узлы одним проходом drain.
    pub(super) async fn drain_step(
        &self,
        db: &PgPool,
        mail: &EmailDispatcher,
    ) -> Result<bool, AppError> {
        let _poll = self.poll_lock.lock().await;
        // Фоновый исполнитель может поставить письмо сразу после почтового опроса.
        let mailed = mail.poll_once(db).await?;
        let processed = runs::run_one(db, self.clock.now()).await?;
        Ok(mailed > 0 || processed)
    }

    /// Обрабатывает до четырёх единиц работы параллельно, каждая в своей транзакции.
    pub(super) async fn poll(&self, db: &PgPool) -> Result<bool, AppError> {
        let _poll = self.poll_lock.lock().await;
        let step = || runs::run_one(db, self.clock.now());
        let (first, second, third, fourth) = tokio::join!(step(), step(), step(), step());
        Ok(first? | second? | third? | fourth?)
    }
}

#[cfg(test)]
mod tests;
