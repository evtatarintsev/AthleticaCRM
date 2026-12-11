//! Очередь `org_emails` на стороне отправки — `DbOrgEmails.claimPending` и переходы `DbOrgEmail`.
//! Аренда и повторы идут по времени базы. Воркер захватывает письма под свободные слоты через
//! `SKIP LOCKED`, фиксирует токен и срок аренды, затем вызывает SMTP вне транзакции.
//! Воркер записывает результат только по действующему токену. Просроченное письмо можно
//! захватить повторно. Если SMTP принял письмо до сбоя записи `SENT`, повтор может отправить
//! вторую копию даже со стабильным `Message-ID`. `SENT` означает зафиксированный приём SMTP.
//! Ручной повтор возвращает только `FAILED` с прежним идентификатором и новым бюджетом.

use std::time::Duration;

use athletica_core::errors::AppError;
use athletica_core::ids::{OrgEmailId, OrgId};
use sqlx::PgConnection;
use uuid::Uuid;

use super::Email;

/// Письмо, захваченное на отправку.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEmail {
    /// Идентификатор письма.
    pub id: OrgEmailId,
    /// Токен именно этого захвата.
    lease_token: Uuid,
    /// Число уже сделанных попыток отправки.
    pub attempt_count: i32,
    /// Само письмо.
    pub email: Email,
}

/// Захватывает до [limit] писем на время [lease] в порядке постановки. `SKIP LOCKED` защищает от
/// конкурентного захвата до фиксации, срок аренды — после фиксации.
pub async fn claim_pending(
    conn: &mut PgConnection,
    limit: i64,
    lease: Duration,
) -> Result<Vec<PendingEmail>, AppError> {
    let rows = sqlx::query_as::<_, (OrgEmailId, Uuid, Vec<String>, String, String, String, i32)>(
        "WITH claimed AS (
             UPDATE org_emails
             SET lease_token = gen_random_uuid(),
                 leased_until = clock_timestamp() + make_interval(secs => $2)
             WHERE id IN (
                 SELECT id FROM org_emails
                 WHERE status = 'PENDING' AND next_attempt_at <= statement_timestamp()
                   AND (leased_until IS NULL OR leased_until <= statement_timestamp())
                 ORDER BY created_at
                 LIMIT $1
                 FOR UPDATE SKIP LOCKED
             )
             RETURNING id, lease_token, to_addresses, subject, text_body, html_body, attempt_count, created_at
         )
         SELECT id, lease_token, to_addresses, subject, text_body, html_body, attempt_count
         FROM claimed ORDER BY created_at",
    )
    .bind(limit)
    .bind(lease.as_secs_f64())
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, lease_token, to, subject, text, html, attempt_count)| PendingEmail {
                id,
                lease_token,
                attempt_count,
                email: Email {
                    subject,
                    text,
                    html,
                    to,
                },
            },
        )
        .collect())
}

/// Отмечает письмо [pending] отправленным при действующей аренде: `PENDING` → `SENT`.
pub async fn mark_sent(conn: &mut PgConnection, pending: &PendingEmail) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET status = 'SENT', sent_at = clock_timestamp(), attempt_count = attempt_count + 1,
             lease_token = NULL, leased_until = NULL
         WHERE id = $1 AND status = 'PENDING' AND lease_token = $2 AND leased_until > clock_timestamp()",
    )
    .bind(pending.id)
    .bind(pending.lease_token)
    .execute(conn)
    .await?;
    Ok(())
}

/// Фиксирует окончательную ошибку [error] письма [pending] при действующей аренде.
pub async fn mark_failed(
    conn: &mut PgConnection,
    pending: &PendingEmail,
    error: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET status = 'FAILED', last_error = $3, attempt_count = attempt_count + 1,
             lease_token = NULL, leased_until = NULL
         WHERE id = $1 AND status = 'PENDING' AND lease_token = $2 AND leased_until > clock_timestamp()",
    )
    .bind(pending.id)
    .bind(pending.lease_token)
    .bind(error)
    .execute(conn)
    .await?;
    Ok(())
}

/// Фиксирует временную ошибку письма [pending] при действующей аренде и назначает повтор через [delay].
pub async fn retry_later(
    conn: &mut PgConnection,
    pending: &PendingEmail,
    delay: Duration,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET attempt_count = attempt_count + 1, next_attempt_at = clock_timestamp() + make_interval(secs => $3),
             lease_token = NULL, leased_until = NULL
         WHERE id = $1 AND status = 'PENDING' AND lease_token = $2 AND leased_until > clock_timestamp()",
    )
    .bind(pending.id)
    .bind(pending.lease_token)
    .bind(delay.as_secs_f64())
    .execute(conn)
    .await?;
    Ok(())
}

/// Возвращает письмо [id] организации [org_id] из `FAILED` в очередь с новым бюджетом.
/// Возвращает `true`, если переход выполнен в транзакции вызывающего кода.
pub async fn retry_failed(
    conn: &mut PgConnection,
    org_id: OrgId,
    id: OrgEmailId,
) -> Result<bool, AppError> {
    let updated = sqlx::query(
        "UPDATE org_emails
         SET status = 'PENDING', attempt_count = 0, last_error = NULL,
             next_attempt_at = statement_timestamp()
         WHERE org_id = $1 AND id = $2 AND status = 'FAILED'",
    )
    .bind(org_id)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(updated.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;
    use sqlx::Acquire;

    use crate::mail::enqueue;

    use super::*;

    /// Срок аренды для DB-тестов захвата.
    const LEASE: Duration = Duration::from_secs(600);

    /// Письмо на адрес [to].
    fn email(to: &str) -> Email {
        Email {
            subject: "Тема".into(),
            text: "Текст".into(),
            html: "<p>Текст</p>".into(),
            to: vec![to.into()],
        }
    }

    /// Статус, число попыток, ошибка и секунды до следующей попытки письма [id].
    async fn state(db: &TestDb, id: OrgEmailId) -> (String, i32, Option<String>, bool, f64) {
        sqlx::query_as(
            "SELECT status, attempt_count, last_error, sent_at IS NOT NULL,
                    EXTRACT(EPOCH FROM next_attempt_at - now())::float8
             FROM org_emails WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn claim_returns_due_letters_in_creation_order() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        enqueue(&mut conn, org, &email("a@example.com"))
            .await
            .unwrap();
        enqueue(&mut conn, org, &email("b@example.com"))
            .await
            .unwrap();
        sqlx::query("UPDATE org_emails SET created_at = now() - interval '1 minute' WHERE to_addresses = '{b@example.com}'")
            .execute(&mut *conn)
            .await
            .unwrap();

        let claimed = claim_pending(&mut conn, 20, LEASE).await.unwrap();
        let to: Vec<&str> = claimed.iter().map(|e| e.email.to[0].as_str()).collect();
        assert_eq!(to, ["b@example.com", "a@example.com"]);
        assert_eq!(claimed[0].attempt_count, 0);
        assert_eq!(claimed[0].email, email("b@example.com"));
        let (_, _, _, _, next_attempt) = state(&db, claimed[0].id).await;
        assert!(next_attempt <= 0.0, "{next_attempt}");
    }

    #[tokio::test]
    async fn concurrent_claim_skips_locked_and_leased_letters() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut first = db.pool.acquire().await.unwrap();
        let mut second = db.pool.acquire().await.unwrap();
        enqueue(&mut first, org, &email("a@example.com"))
            .await
            .unwrap();

        let mut tx = first.begin().await.unwrap();
        let claimed = claim_pending(&mut tx, 1, LEASE).await.unwrap();
        assert_eq!(claimed.len(), 1);
        let overlapping =
            tokio::time::timeout(Duration::from_secs(5), claim_pending(&mut second, 1, LEASE))
                .await
                .unwrap()
                .unwrap();
        assert!(overlapping.is_empty());
        tx.commit().await.unwrap();
        assert!(
            claim_pending(&mut second, 1, LEASE)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn expired_lease_can_be_reclaimed_and_its_results_are_ignored() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut first = db.pool.acquire().await.unwrap();
        let mut second = db.pool.acquire().await.unwrap();
        enqueue(&mut first, org, &email("a@example.com"))
            .await
            .unwrap();
        let old = claim_pending(&mut first, 1, LEASE).await.unwrap().remove(0);
        sqlx::query(
            "UPDATE org_emails SET leased_until = now() - interval '1 second' WHERE id = $1",
        )
        .bind(old.id)
        .execute(&mut *first)
        .await
        .unwrap();

        mark_sent(&mut first, &old).await.unwrap();
        let current = claim_pending(&mut second, 1, LEASE)
            .await
            .unwrap()
            .remove(0);
        assert_eq!(old.id, current.id);
        assert_ne!(old.lease_token, current.lease_token);
        mark_sent(&mut first, &old).await.unwrap();
        mark_failed(&mut first, &old, "старый отказ").await.unwrap();
        retry_later(&mut first, &old, Duration::from_secs(60))
            .await
            .unwrap();

        let (status, attempts, error, sent, delay) = state(&db, current.id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("PENDING", 0, None, false)
        );
        assert!(delay <= 0.0, "{delay}");
        let (token, active): (Uuid, bool) = sqlx::query_as(
            "SELECT lease_token, leased_until > now() FROM org_emails WHERE id = $1",
        )
        .bind(current.id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!((token, active), (current.lease_token, true));

        mark_sent(&mut second, &current).await.unwrap();
        let (status, attempts, error, sent, _) = state(&db, current.id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("SENT", 1, None, true)
        );
    }

    #[tokio::test]
    async fn retry_releases_lease_and_delays_next_claim() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        enqueue(&mut conn, org, &email("a@example.com"))
            .await
            .unwrap();
        let pending = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        let id = pending.id;

        retry_later(&mut conn, &pending, Duration::from_secs(60))
            .await
            .unwrap();
        let (status, attempts, error, sent, delay) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("PENDING", 1, None, false)
        );
        assert!((59.0..=60.0).contains(&delay), "{delay}");
        assert!(claim_pending(&mut conn, 1, LEASE).await.unwrap().is_empty());

        sqlx::query("UPDATE org_emails SET next_attempt_at = now() WHERE id = $1")
            .bind(id)
            .execute(&mut *conn)
            .await
            .unwrap();
        let pending = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        mark_failed(&mut conn, &pending, "отказ").await.unwrap();
        mark_sent(&mut conn, &pending).await.unwrap();
        retry_later(&mut conn, &pending, Duration::ZERO)
            .await
            .unwrap();
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), sent),
            ("FAILED", 2, Some("отказ"), false)
        );
    }

    #[tokio::test]
    async fn manual_retry_reopens_only_failed_letter_in_its_org() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let other_org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        let original = email("a@example.com");
        enqueue(&mut conn, org, &original).await.unwrap();
        let failed = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        let id = failed.id;
        sqlx::query(
            "UPDATE org_emails SET attempt_count = 4, next_attempt_at = now() + interval '1 hour' WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
        mark_failed(&mut conn, &failed, "отказ").await.unwrap();

        assert!(!retry_failed(&mut conn, other_org, id).await.unwrap());
        let mut tx = conn.begin().await.unwrap();
        assert!(retry_failed(&mut tx, org, id).await.unwrap());
        tx.rollback().await.unwrap();
        let (status, attempts, error, sent, delay) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), sent),
            ("FAILED", 5, Some("отказ"), false)
        );
        assert!(delay > 0.0, "{delay}");

        assert!(retry_failed(&mut conn, org, id).await.unwrap());
        assert!(!retry_failed(&mut conn, org, id).await.unwrap());
        let (status, attempts, error, sent, delay) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("PENDING", 0, None, false)
        );
        assert!(delay <= 0.0, "{delay}");
        let reclaimed = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        assert_eq!(reclaimed.id, id);
        assert_eq!(reclaimed.email, original);
        assert_eq!(reclaimed.attempt_count, 0);

        mark_sent(&mut conn, &reclaimed).await.unwrap();
        assert!(!retry_failed(&mut conn, org, id).await.unwrap());
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("SENT", 1, None, true)
        );
        assert!(claim_pending(&mut conn, 1, LEASE).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn lost_smtp_confirmation_can_send_the_same_letter_twice() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        let original = email("a@example.com");
        enqueue(&mut conn, org, &original).await.unwrap();
        let first = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        let id = first.id;

        // Приём SMTP переживает откат подтверждения в БД.
        let mut accepted_by_smtp = vec![(first.id, first.email.clone())];
        let mut tx = conn.begin().await.unwrap();
        mark_sent(&mut tx, &first).await.unwrap();
        tx.rollback().await.unwrap();
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("PENDING", 0, None, false)
        );
        assert!(!retry_failed(&mut conn, org, id).await.unwrap());

        sqlx::query(
            "UPDATE org_emails SET leased_until = now() - interval '1 second' WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *conn)
        .await
        .unwrap();
        let retry = claim_pending(&mut conn, 1, LEASE).await.unwrap().remove(0);
        accepted_by_smtp.push((retry.id, retry.email.clone()));
        mark_sent(&mut conn, &retry).await.unwrap();
        assert_eq!(accepted_by_smtp, [(id, original.clone()), (id, original)]);
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("SENT", 1, None, true)
        );
    }
}
