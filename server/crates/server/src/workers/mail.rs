//! Отправка писем из очереди `org_emails` — аналог `DbEmailDispatcher.pollOnce`. Успех переводит письмо в `SENT`;
//! ошибка отправки считается временной: письмо остаётся `PENDING` и повторяется через минуту, а на пятой неудаче
//! переходит в `FAILED`. SMTP вызывается вне транзакции; токен аренды защищает запись результата.

use std::sync::Arc;
use std::time::Duration;

use athletica_core::errors::AppError;
use domain::mail::Mailbox;
use domain::mail::outbox::{self, PendingEmail};
use sqlx::PgPool;
use tokio::sync::Mutex;
use tokio::task::JoinSet;

/// Число одновременных отправок на экземпляр воркера.
pub(super) const SMTP_SLOTS: i64 = 4;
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
    /// Общие слоты фонового прохода и синхронного drain.
    poll_lock: Mutex<()>,
}

impl EmailDispatcher {
    /// Диспетчер, отправляющий через [mailbox].
    pub fn new(mailbox: Arc<dyn Mailbox>) -> Self {
        Self {
            mailbox,
            poll_lock: Mutex::new(()),
        }
    }

    /// Отправляет одну порцию писем из очереди и возвращает число захваченных писем.
    pub async fn poll_once(&self, db: &PgPool) -> Result<usize, AppError> {
        let _poll = self.poll_lock.lock().await;
        let claimed = {
            let mut tx = db.begin().await?;
            let claimed = outbox::claim_pending(&mut tx, SMTP_SLOTS, LEASE).await?;
            tx.commit().await?;
            claimed
        };
        let count = claimed.len();
        let mut sends = JoinSet::new();
        for pending in claimed {
            let mailbox = self.mailbox.clone();
            let db = db.clone();
            sends.spawn(async move { Self::dispatch(&db, mailbox.as_ref(), &pending).await });
        }
        let mut result = Ok(());
        while let Some(sent) = sends.join_next().await {
            result = result.and(sent.map_err(|err| AppError::Internal(err.into())).flatten());
        }
        result?;
        Ok(count)
    }

    /// Отправляет письмо [pending] и отмечает результат.
    async fn dispatch(
        db: &PgPool,
        mailbox: &dyn Mailbox,
        pending: &PendingEmail,
    ) -> Result<(), AppError> {
        let sent = mailbox.send(pending.id, &pending.email).await;
        let mut conn = db.acquire().await?;
        match sent {
            Ok(()) => outbox::mark_sent(&mut conn, pending).await,
            Err(err) => {
                let attempt = pending.attempt_count + 1;
                let error = format!("{err:#}");
                tracing::warn!(
                    "Не удалось отправить письмо {}, попытка {attempt}: {error}",
                    pending.id
                );
                if attempt >= MAX_ATTEMPTS {
                    outbox::mark_failed(&mut conn, pending, &error).await
                } else {
                    outbox::retry_later(&mut conn, pending, RETRY_DELAY).await
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::OrgEmailId;
    use athletica_core::testing::TestDb;
    use domain::mail::{Email, MailFuture, enqueue};
    use tokio::sync::Semaphore;

    use super::*;
    use crate::workers::testing::StubMailbox;

    /// Ящик для проверки числа отправок до завершения прохода.
    struct PausedMailbox {
        /// Запущенные отправки.
        started: Semaphore,
        /// Разрешения завершить отправку.
        finish: Semaphore,
    }

    impl Mailbox for PausedMailbox {
        fn send<'a>(&'a self, _: OrgEmailId, _: &'a Email) -> MailFuture<'a> {
            Box::pin(async move {
                self.started.add_permits(1);
                self.finish.acquire().await.unwrap().forget();
                Ok(())
            })
        }
    }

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
        enqueue(&mut conn, org, &email(to)).await.unwrap()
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
    async fn claims_only_enough_letters_for_concurrent_sends() {
        let db = TestDb::new().await.unwrap();
        for index in 0..=SMTP_SLOTS {
            schedule(&db, &format!("letter{index}@example.com")).await;
        }
        let mailbox = Arc::new(PausedMailbox {
            started: Semaphore::new(0),
            finish: Semaphore::new(0),
        });
        let dispatcher = Arc::new(EmailDispatcher::new(mailbox.clone()));
        let poll = tokio::spawn({
            let dispatcher = dispatcher.clone();
            let pool = db.pool.clone();
            async move { dispatcher.poll_once(&pool).await.unwrap() }
        });
        tokio::time::timeout(
            Duration::from_secs(5),
            mailbox.started.acquire_many(SMTP_SLOTS as u32),
        )
        .await
        .unwrap()
        .unwrap()
        .forget();

        let leased: i64 =
            sqlx::query_scalar("SELECT count(*) FROM org_emails WHERE lease_token IS NOT NULL")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(leased, SMTP_SLOTS);

        mailbox.finish.add_permits(SMTP_SLOTS as usize + 1);
        assert_eq!(poll.await.unwrap(), SMTP_SLOTS as usize);
        assert_eq!(dispatcher.poll_once(&db.pool).await.unwrap(), 1);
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
