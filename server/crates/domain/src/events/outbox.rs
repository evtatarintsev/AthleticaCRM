//! Очередь `domain_events` на стороне обработки — SQL `DomainEventWorker` и `FailedDomainEvents`.
//! Повторы, как в Kotlin, идут по системному времени базы (`now()`), а не по бизнес-часам: это
//! расписание очереди, а не время продукта.

use std::time::Duration;

use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use sqlx::PgConnection;
use uuid::Uuid;

/// Сколько попыток обработки даётся событию до пометки неуспешным (`MAX_ATTEMPTS`).
pub const MAX_ATTEMPTS: i32 = 12;

/// Задержка перед первой повторной попыткой.
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(10);

/// Наибольшая задержка между попытками.
const MAX_RETRY_DELAY: Duration = Duration::from_secs(3600);

/// Запись outbox (`DomainEventRecord`).
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct EventRecord {
    /// Идентификатор записи.
    pub id: Uuid,
    /// Организация, в которой произошло событие.
    pub org_id: OrgId,
    /// Простое имя класса события Kotlin, по нему ищутся обработчики.
    pub event_type: String,
    /// JSON-тело события с дискриминатором `type`.
    pub payload: String,
    /// Число неудачных попыток обработки.
    pub retry_count: i32,
}

/// До [limit] событий, чья очередная попытка наступила, в порядке создания (`fetchPending`).
/// `SKIP LOCKED` — как в Kotlin: строки, выбираемые параллельной транзакцией, пропускаются.
pub async fn due(conn: &mut PgConnection, limit: i64) -> Result<Vec<EventRecord>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, org_id, event_type, payload::text AS payload, retry_count
         FROM domain_events
         WHERE processed_at IS NULL AND failed_at IS NULL AND next_attempt_at <= now()
         ORDER BY created_at
         LIMIT $1
         FOR UPDATE SKIP LOCKED",
    )
    .bind(limit)
    .fetch_all(conn)
    .await?)
}

/// Отмечает событие [id] обработанным.
pub async fn mark_processed(conn: &mut PgConnection, id: Uuid) -> Result<(), AppError> {
    sqlx::query("UPDATE domain_events SET processed_at = now() WHERE id = $1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Учитывает неудачную попытку обработки [record] с ошибкой [error] (`registerFailure`): назначает следующую
/// попытку через [`retry_delay`] или, если попыток стало [`MAX_ATTEMPTS`], помечает событие неуспешным —
/// тогда возвращает `true`.
pub async fn register_failure(
    conn: &mut PgConnection,
    record: &EventRecord,
    error: &str,
) -> Result<bool, AppError> {
    let attempts = record.retry_count + 1;
    sqlx::query(
        "UPDATE domain_events
         SET retry_count = $2,
             last_error = $3,
             next_attempt_at = now() + make_interval(secs => $4),
             failed_at = CASE WHEN $2 >= $5 THEN now() END
         WHERE id = $1",
    )
    .bind(record.id)
    .bind(attempts)
    .bind(error)
    .bind(retry_delay(record.retry_count).as_secs_f64())
    .bind(MAX_ATTEMPTS)
    .execute(conn)
    .await?;
    Ok(attempts >= MAX_ATTEMPTS)
}

/// Задержка перед следующей попыткой после [failed_attempts] уже неудачных: 10 с · 2^n, но не больше часа.
/// Между первой и последней из [`MAX_ATTEMPTS`] попыток — около 3,5 часа (комментарий Kotlin обещает 10).
pub fn retry_delay(failed_attempts: i32) -> Duration {
    match u32::try_from(failed_attempts) {
        Ok(n) if n < 20 => (FIRST_RETRY_DELAY * (1 << n)).min(MAX_RETRY_DELAY),
        Ok(_) => MAX_RETRY_DELAY,
        Err(_) => FIRST_RETRY_DELAY,
    }
}

/// Общая область выборки для просмотра и возврата событий в очередь.
const FAILED_IN_SCOPE: &str = "WHERE failed_at IS NOT NULL
           AND ($1::uuid IS NULL OR org_id = $1)
           AND ($2::uuid IS NULL OR id = $2)";

/// Число неуспешных событий с ограничениями [org_id] и [event_id].
pub async fn count_failed(
    conn: &mut PgConnection,
    org_id: Option<OrgId>,
    event_id: Option<Uuid>,
) -> Result<i64, AppError> {
    Ok(sqlx::query_scalar(&format!(
        "SELECT count(*) FROM domain_events {FAILED_IN_SCOPE}"
    ))
    .bind(org_id)
    .bind(event_id)
    .fetch_one(conn)
    .await?)
}

/// Возвращает неуспешные события в обработку (`FailedDomainEvents.retry`): сбрасывает `failed_at`, счётчик
/// попыток и время следующей попытки. [org_id] ограничивает организацией, [event_id] — одним событием;
/// `None` — без ограничения. Возвращает число перезапущенных событий.
pub async fn retry_failed(
    conn: &mut PgConnection,
    org_id: Option<OrgId>,
    event_id: Option<Uuid>,
) -> Result<u64, AppError> {
    Ok(sqlx::query(
        &format!("UPDATE domain_events SET failed_at = NULL, retry_count = 0, next_attempt_at = now() {FAILED_IN_SCOPE}"),
    )
    .bind(org_id)
    .bind(event_id)
    .execute(conn)
    .await?
    .rows_affected())
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;

    use super::*;

    /// Событие организации [org_id] с типом [event_type] и смещением `created_at` [offset_secs].
    async fn insert(db: &TestDb, org_id: OrgId, event_type: &str, offset_secs: i32) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO domain_events (id, org_id, event_type, payload, created_at)
             VALUES ($1, $2, $3, '{\"type\":\"X\"}', now() + make_interval(secs => $4))",
        )
        .bind(id)
        .bind(org_id)
        .bind(event_type)
        .bind(f64::from(offset_secs))
        .execute(&db.pool)
        .await
        .unwrap();
        id
    }

    #[test]
    fn retry_delay_doubles_up_to_an_hour() {
        let secs: Vec<u64> = (0..12).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(
            secs,
            [10, 20, 40, 80, 160, 320, 640, 1280, 2560, 3600, 3600, 3600]
        );
        assert_eq!(retry_delay(40), MAX_RETRY_DELAY);
    }

    #[tokio::test]
    async fn due_skips_processed_failed_and_future_and_keeps_creation_order() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let later = insert(&db, org, "Later", 0).await;
        let earlier = insert(&db, org, "Earlier", -10).await;
        let processed = insert(&db, org, "Processed", -20).await;
        let failed = insert(&db, org, "Failed", -30).await;
        let future = insert(&db, org, "Future", -40).await;
        sqlx::query("UPDATE domain_events SET processed_at = now() WHERE id = $1")
            .bind(processed)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE domain_events SET failed_at = now() WHERE id = $1")
            .bind(failed)
            .execute(&db.pool)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE domain_events SET next_attempt_at = now() + interval '1 minute' WHERE id = $1",
        )
        .bind(future)
        .execute(&db.pool)
        .await
        .unwrap();

        let mut conn = db.pool.acquire().await.unwrap();
        let ids: Vec<Uuid> = due(&mut conn, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, [earlier, later]);
        assert_eq!(due(&mut conn, 1).await.unwrap()[0].id, earlier);
    }

    #[tokio::test]
    async fn locked_rows_are_skipped() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let first = insert(&db, org, "A", -10).await;
        let second = insert(&db, org, "B", 0).await;
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(due(&mut tx, 1).await.unwrap()[0].id, first);
        let mut other = db.pool.acquire().await.unwrap();
        let ids: Vec<Uuid> = due(&mut other, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, [second]);
    }

    #[tokio::test]
    async fn failures_reschedule_then_mark_failed_and_retry_failed_resets() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let id = insert(&db, org, "A", 0).await;
        let mut conn = db.pool.acquire().await.unwrap();
        let record = due(&mut conn, 10).await.unwrap().remove(0);

        assert!(!register_failure(&mut conn, &record, "сбой").await.unwrap());
        let (count, error, delay, failed): (i32, String, f64, bool) = sqlx::query_as(
            "SELECT retry_count, last_error, EXTRACT(EPOCH FROM next_attempt_at - now())::float8,
                    failed_at IS NOT NULL
             FROM domain_events WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        assert_eq!((count, error.as_str(), failed), (1, "сбой", false));
        assert!((9.0..=10.0).contains(&delay), "{delay}");
        assert!(due(&mut conn, 10).await.unwrap().is_empty());

        let last = EventRecord {
            retry_count: MAX_ATTEMPTS - 1,
            ..record
        };
        assert!(register_failure(&mut conn, &last, "снова").await.unwrap());
        let (count, failed): (i32, bool) = sqlx::query_as(
            "SELECT retry_count, failed_at IS NOT NULL FROM domain_events WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        assert_eq!((count, failed), (MAX_ATTEMPTS, true));

        let other_org = OrgId(Uuid::now_v7());
        assert_eq!(
            retry_failed(&mut conn, Some(other_org), None)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            retry_failed(&mut conn, Some(org), Some(id)).await.unwrap(),
            1
        );
        let record = due(&mut conn, 10).await.unwrap().remove(0);
        assert_eq!((record.id, record.retry_count), (id, 0));
    }
}
