//! Очередь `org_emails` на стороне отправки — `DbOrgEmails.claimPending` и переходы `DbOrgEmail`.
//! Аренда и повторы, как в Kotlin, идут по системному времени базы (`now()`): это расписание очереди.
//! Переходы меняют строку, только пока она `PENDING`: повторная отметка ничего не делает.

use std::time::Duration;

use athletica_core::errors::AppError;
use athletica_core::ids::OrgEmailId;
use sqlx::PgConnection;

use super::Email;

/// Письмо, захваченное на отправку.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEmail {
    /// Идентификатор письма.
    pub id: OrgEmailId,
    /// Число уже сделанных попыток отправки.
    pub attempt_count: i32,
    /// Само письмо.
    pub email: Email,
}

/// Захватывает до [limit] писем, готовых к отправке, на время [lease] (`claimPending`): сдвигает им
/// `next_attempt_at`, поэтому другие реплики не возьмут их, пока аренда не истечёт, а `SKIP LOCKED` не даёт
/// двум конкурентным захватам выбрать одни и те же строки. Если процесс упадёт до отметки результата, письмо
/// снова станет доступно после [lease]. Порядок — по времени постановки.
pub async fn claim_pending(
    conn: &mut PgConnection,
    limit: i64,
    lease: Duration,
) -> Result<Vec<PendingEmail>, AppError> {
    let rows: Vec<(OrgEmailId, Vec<String>, String, String, String, i32)> = sqlx::query_as(
        "WITH claimed AS (
             UPDATE org_emails
             SET next_attempt_at = now() + make_interval(secs => $2)
             WHERE id IN (
                 SELECT id FROM org_emails
                 WHERE status = 'PENDING' AND next_attempt_at <= now()
                 ORDER BY created_at
                 LIMIT $1
                 FOR UPDATE SKIP LOCKED
             )
             RETURNING id, to_addresses, subject, text_body, html_body, attempt_count, created_at
         )
         SELECT id, to_addresses, subject, text_body, html_body, attempt_count
         FROM claimed ORDER BY created_at",
    )
    .bind(limit)
    .bind(lease.as_secs_f64())
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, to, subject, text, html, attempt_count)| PendingEmail {
                id,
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

/// Отмечает письмо [id] отправленным: `PENDING` → `SENT`.
pub async fn mark_sent(conn: &mut PgConnection, id: OrgEmailId) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET status = 'SENT', sent_at = now(), attempt_count = attempt_count + 1
         WHERE id = $1 AND status = 'PENDING'",
    )
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Отмечает письмо [id] окончательно не отправленным с ошибкой [error]: `PENDING` → `FAILED`.
pub async fn mark_failed(
    conn: &mut PgConnection,
    id: OrgEmailId,
    error: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET status = 'FAILED', last_error = $2, attempt_count = attempt_count + 1
         WHERE id = $1 AND status = 'PENDING'",
    )
    .bind(id)
    .bind(error)
    .execute(conn)
    .await?;
    Ok(())
}

/// Оставляет письмо [id] в `PENDING` после неудачной попытки и откладывает следующую на [delay].
pub async fn retry_later(
    conn: &mut PgConnection,
    id: OrgEmailId,
    delay: Duration,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE org_emails
         SET attempt_count = attempt_count + 1, next_attempt_at = now() + make_interval(secs => $2)
         WHERE id = $1 AND status = 'PENDING'",
    )
    .bind(id)
    .bind(delay.as_secs_f64())
    .execute(conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;

    use super::*;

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
    async fn claim_leases_pending_in_creation_order_once() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        email("a@example.com")
            .schedule(&mut conn, org)
            .await
            .unwrap();
        email("b@example.com")
            .schedule(&mut conn, org)
            .await
            .unwrap();
        sqlx::query("UPDATE org_emails SET created_at = now() - interval '1 minute' WHERE to_addresses = '{b@example.com}'")
            .execute(&mut *conn)
            .await
            .unwrap();

        let claimed = claim_pending(&mut conn, 20, Duration::from_secs(600))
            .await
            .unwrap();
        let to: Vec<&str> = claimed.iter().map(|e| e.email.to[0].as_str()).collect();
        assert_eq!(to, ["b@example.com", "a@example.com"]);
        assert_eq!(claimed[0].attempt_count, 0);
        assert_eq!(claimed[0].email, email("b@example.com"));
        let (_, _, _, _, lease) = state(&db, claimed[0].id).await;
        assert!((599.0..=600.0).contains(&lease), "{lease}");
        assert!(
            claim_pending(&mut conn, 20, Duration::from_secs(600))
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn transitions_change_only_pending_rows() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        email("a@example.com")
            .schedule(&mut conn, org)
            .await
            .unwrap();
        let id = claim_pending(&mut conn, 1, Duration::ZERO).await.unwrap()[0].id;

        retry_later(&mut conn, id, Duration::from_secs(60))
            .await
            .unwrap();
        let (status, attempts, error, sent, delay) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("PENDING", 1, None, false)
        );
        assert!((59.0..=60.0).contains(&delay), "{delay}");

        mark_failed(&mut conn, id, "отказ").await.unwrap();
        mark_sent(&mut conn, id).await.unwrap();
        retry_later(&mut conn, id, Duration::ZERO).await.unwrap();
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error.as_deref(), sent),
            ("FAILED", 2, Some("отказ"), false)
        );
    }

    #[tokio::test]
    async fn mark_sent_records_sending() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        email("a@example.com")
            .schedule(&mut conn, org)
            .await
            .unwrap();
        let id = claim_pending(&mut conn, 1, Duration::ZERO).await.unwrap()[0].id;
        mark_sent(&mut conn, id).await.unwrap();
        let (status, attempts, error, sent, _) = state(&db, id).await;
        assert_eq!(
            (status.as_str(), attempts, error, sent),
            ("SENT", 1, None, true)
        );
    }
}
