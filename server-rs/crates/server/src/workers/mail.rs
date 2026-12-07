//! Отправка писем из очереди `org_emails` — аналог `DbEmailDispatcher.pollOnce`. Успех переводит письмо в `SENT`;
//! ошибка отправки считается временной: письмо остаётся `PENDING` и повторяется через минуту, а на пятой неудаче
//! переходит в `FAILED`. SMTP вызывается вне транзакции: от двойной отправки защищает аренда в
//! [`outbox::claim_pending`].

use std::sync::Arc;
use std::time::Duration;

use athletica_core::errors::AppError;
use domain::mail::Mailbox;
use domain::mail::outbox::{self, PendingEmail};
use sqlx::PgPool;

/// Сколько писем захватывается за проход.
const BATCH_SIZE: i64 = 20;
/// Сколько попыток отправки даётся письму.
const MAX_ATTEMPTS: i32 = 5;
/// Пауза перед повторной попыткой.
const RETRY_DELAY: Duration = Duration::from_secs(60);
/// Аренда захваченного письма.
const LEASE: Duration = Duration::from_secs(600);

/// Диспетчер писем поверх ящика отправителя.
pub struct EmailDispatcher {
    /// Ящик, через который уходят письма.
    mailbox: Arc<dyn Mailbox>,
}

impl EmailDispatcher {
    /// Диспетчер, отправляющий через [mailbox].
    pub fn new(mailbox: Arc<dyn Mailbox>) -> Self {
        Self { mailbox }
    }

    /// Отправляет одну порцию писем из очереди и возвращает число захваченных писем.
    pub async fn poll_once(&self, db: &PgPool) -> Result<usize, AppError> {
        let claimed = {
            let mut tx = db.begin().await?;
            let claimed = outbox::claim_pending(&mut tx, BATCH_SIZE, LEASE).await?;
            tx.commit().await?;
            claimed
        };
        for pending in &claimed {
            self.dispatch(db, pending).await?;
        }
        Ok(claimed.len())
    }

    /// Отправляет письмо [pending] и отмечает результат.
    async fn dispatch(&self, db: &PgPool, pending: &PendingEmail) -> Result<(), AppError> {
        let sent = self.mailbox.send(&pending.email).await;
        let mut conn = db.acquire().await?;
        match sent {
            Ok(()) => outbox::mark_sent(&mut conn, pending.id).await,
            Err(err) => {
                let attempt = pending.attempt_count + 1;
                let error = format!("{err:#}");
                tracing::warn!(
                    "Не удалось отправить письмо {}, попытка {attempt}: {error}",
                    pending.id
                );
                if attempt >= MAX_ATTEMPTS {
                    outbox::mark_failed(&mut conn, pending.id, &error).await
                } else {
                    outbox::retry_later(&mut conn, pending.id, RETRY_DELAY).await
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::OrgEmailId;
    use athletica_core::testing::TestDb;
    use domain::mail::Email;

    use super::*;
    use crate::workers::testing::StubMailbox;

    /// Письмо на адрес [to].
    fn email(to: &str) -> Email {
        Email {
            subject: "Тема".into(),
            text: "Текст".into(),
            html: "<p>Текст</p>".into(),
            to: vec![to.into()],
        }
    }

    /// Ставит письмо [to] в очередь и возвращает его идентификатор.
    async fn schedule(db: &TestDb, to: &str) -> OrgEmailId {
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        email(to).schedule(&mut conn, org).await.unwrap();
        sqlx::query_scalar("SELECT id FROM org_emails WHERE $1 = ANY(to_addresses)")
            .bind(to)
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    /// Статус, число попыток, ошибка и секунды до следующей попытки письма [id].
    async fn state(db: &TestDb, id: OrgEmailId) -> (String, i32, Option<String>, f64) {
        sqlx::query_as(
            "SELECT status, attempt_count, last_error,
                    EXTRACT(EPOCH FROM next_attempt_at - now())::float8
             FROM org_emails WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn sent_letter_is_marked_sent() {
        let db = TestDb::new().await.unwrap();
        let id = schedule(&db, "a@example.com").await;
        let mailbox = Arc::new(StubMailbox::default());
        let dispatcher = EmailDispatcher::new(mailbox.clone());

        assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 1);
        assert_eq!(mailbox.sent(), [email("a@example.com")]);
        let (status, attempts, error, _) = state(&db, id).await;
        assert_eq!((status.as_str(), attempts, error), ("SENT", 1, None));
        assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn failed_sending_is_retried_and_fifth_failure_is_final() {
        let db = TestDb::new().await.unwrap();
        let id = schedule(&db, "a@example.com").await;
        let dispatcher = EmailDispatcher::new(Arc::new(StubMailbox::failing()));

        dispatcher.poll_once(&db.pool).await.unwrap();
        let (status, attempts, error, delay) = state(&db, id).await;
        assert_eq!((status.as_str(), attempts, error), ("PENDING", 1, None));
        assert!((59.0..=60.0).contains(&delay), "{delay}");
        assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 0);

        sqlx::query(
            "UPDATE org_emails SET attempt_count = 4, next_attempt_at = now() WHERE id = $1",
        )
        .bind(id)
        .execute(&db.pool)
        .await
        .unwrap();
        dispatcher.poll_once(&db.pool).await.unwrap();
        let (status, attempts, error, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref()),
            ("FAILED", 5, Some("SMTP недоступен"))
        );
    }
}
