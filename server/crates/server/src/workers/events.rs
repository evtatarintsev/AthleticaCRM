//! Шина доменных событий на стороне обработки — аналог `DomainEventBus` (регистрация обработчиков и `dispatch`)
//! и `DomainEventWorker.processBatch`. Гарантия — at-least-once: упав между обработкой и отметкой, событие
//! повторится; обработчики вызываются вне транзакции и открывают свои.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use anyhow::Context;
use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use domain::events::DomainEvent;
use domain::events::outbox::{self, EventRecord, MAX_ATTEMPTS};
use sqlx::PgPool;

/// Сколько событий выбирается за одну итерацию.
pub const BATCH_SIZE: usize = 10;

/// Результат обработчика: обработчики хранятся как `dyn`, поэтому future — в коробке.
pub type HandlerFuture = Pin<Box<dyn Future<Output = Result<(), AppError>> + Send>>;

/// Обработчик события организации.
type Handler = Box<dyn Fn(OrgId, DomainEvent) -> HandlerFuture + Send + Sync>;

/// Обработчики событий по `event_type`; у типа может быть несколько обработчиков.
#[derive(Default)]
pub struct EventBus {
    /// Обработчики по простому имени класса события.
    handlers: HashMap<&'static str, Vec<Handler>>,
}

impl EventBus {
    /// Регистрирует [handler] для событий типа [event_type] — имени варианта [`DomainEvent`]
    /// (`DomainEvent::event_type`, в Kotlin — `E::class.simpleName`).
    pub fn on(
        &mut self,
        event_type: &'static str,
        handler: impl Fn(OrgId, DomainEvent) -> HandlerFuture + Send + Sync + 'static,
    ) {
        self.handlers
            .entry(event_type)
            .or_default()
            .push(Box::new(handler));
    }

    /// Передаёт событие [record] всем обработчикам его типа; нет обработчиков — предупреждение в лог и успех.
    /// Ошибка — если `payload` не разбирается, его `type` не совпадает с `event_type` (в Kotlin — ошибка
    /// приведения типа) или упал хотя бы один обработчик.
    pub async fn dispatch(&self, record: &EventRecord) -> Result<(), AppError> {
        let Some(handlers) = self.handlers.get(record.event_type.as_str()) else {
            tracing::warn!(
                "Нет обработчиков для события {}, id={}",
                record.event_type,
                record.id
            );
            return Ok(());
        };
        let event: DomainEvent = serde_json::from_str(&record.payload)
            .with_context(|| format!("payload события {} не разобран", record.id))?;
        if event.event_type() != record.event_type {
            return Err(anyhow::anyhow!(
                "payload {} не соответствует event_type {}",
                event.event_type(),
                record.event_type
            )
            .into());
        }
        for handler in handlers {
            handler(record.org_id, event.clone()).await?;
        }
        Ok(())
    }

    /// Обрабатывает одну пачку событий, чья очередная попытка наступила, и возвращает её размер. Ошибка
    /// обработки события назначает повтор или, после [`MAX_ATTEMPTS`] попыток, помечает событие неуспешным.
    pub async fn process_batch(&self, db: &PgPool) -> Result<usize, AppError> {
        let records = {
            let mut tx = db.begin().await?;
            let records = outbox::due(&mut tx, BATCH_SIZE as i64).await?;
            tx.commit().await?;
            records
        };
        for record in &records {
            let result = async {
                self.dispatch(record).await?;
                outbox::mark_processed(&mut *db.acquire().await?, record.id).await
            }
            .await;
            if let Err(err) = result {
                // `{:#}` — с причинами, как `e.message` Kotlin с вложенным исключением
                let error = format!("{err:#}");
                tracing::error!(
                    "Ошибка обработки события {} ({}): {error}",
                    record.id,
                    record.event_type
                );
                if outbox::register_failure(&mut *db.acquire().await?, record, &error).await? {
                    tracing::error!(
                        "Событие {} ({}) исчерпало {MAX_ATTEMPTS} попыток и помечено неуспешным",
                        record.id,
                        record.event_type
                    );
                }
            }
        }
        Ok(records.len())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use athletica_core::testing::TestDb;
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::*;

    /// Эталон payload события [name], записанный Kotlin (`domain/testdata/events`).
    fn golden(name: &str) -> Value {
        let path = format!(
            "{}/../domain/testdata/events/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Строка outbox, как её пишет `DomainEventBus.publish`: тип [event_type] и тело [payload].
    async fn insert(db: &TestDb, org_id: OrgId, event_type: &str, payload: &Value) -> Uuid {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(org_id)
        .bind(event_type)
        .bind(sqlx::types::Json(payload))
        .execute(&db.pool)
        .await
        .unwrap();
        id
    }

    /// Число попыток, наличие ошибки, отметки обработки и неуспеха события [id].
    async fn state(db: &TestDb, id: Uuid) -> (i32, Option<String>, bool, bool) {
        sqlx::query_as(
            "SELECT retry_count, last_error, processed_at IS NOT NULL, failed_at IS NOT NULL
             FROM domain_events WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
    }

    /// События, полученные обработчиком, с организацией.
    type Seen = Arc<Mutex<Vec<(OrgId, DomainEvent)>>>;

    /// Шина с обработчиком всех типов, который запоминает полученные события и отвечает [result].
    fn recording_bus(result: fn() -> Result<(), AppError>) -> (EventBus, Seen) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let mut bus = EventBus::default();
        for event_type in [
            "SessionCancelled",
            "AttendanceMarked",
            "AttendanceChanged",
            "SessionCompleted",
        ] {
            let seen = seen.clone();
            bus.on(event_type, move |org_id, event| {
                seen.lock().unwrap().push((org_id, event));
                Box::pin(async move { result() })
            });
        }
        (bus, seen)
    }

    #[tokio::test]
    async fn every_kotlin_event_type_reaches_its_handler() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let cancelled = json!({
            "type": "SessionCancelled",
            "sessionId": "0190a1b2-c3d4-7e5f-8a9b-000000000001",
            "groupId": "0190a1b2-c3d4-7e5f-8a9b-000000000002",
            "date": "2026-12-07",
            "cancelledBy": "0190a1b2-c3d4-7e5f-8a9b-000000000007",
        });
        let payloads = [
            ("SessionCancelled", cancelled),
            ("AttendanceMarked", golden("AttendanceMarked")),
            ("AttendanceChanged", golden("AttendanceChanged")),
            ("SessionCompleted", golden("SessionCompleted")),
        ];
        let mut tx = db.pool.begin().await.unwrap();
        let now = "2026-12-07T08:00:00Z".parse().unwrap();
        for (_, payload) in &payloads {
            let event = serde_json::from_value(payload.clone()).unwrap();
            domain::events::publish((&ctx).into(), &mut tx, &event, now)
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM domain_events")
            .fetch_all(&db.pool)
            .await
            .unwrap();
        let (bus, seen) = recording_bus(|| Ok(()));

        assert_eq!(bus.process_batch(&db.pool).await.unwrap(), 4);

        let seen = seen.lock().unwrap().clone();
        assert_eq!(seen.len(), 4);
        for (event_type, payload) in &payloads {
            let (org_id, event) = seen
                .iter()
                .find(|(_, event)| event.event_type() == *event_type)
                .unwrap();
            assert_eq!(*org_id, ctx.org_id);
            assert_eq!(
                &serde_json::to_value(event).unwrap(),
                payload,
                "{event_type}"
            );
        }
        for id in ids {
            assert_eq!(state(&db, id).await, (0, None, true, false));
        }
        assert_eq!(bus.process_batch(&db.pool).await.unwrap(), 0);
    }

    #[tokio::test]
    async fn unknown_keys_in_payload_are_ignored() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut payload = golden("AttendanceMarked");
        payload["newField"] = json!(1);
        let id = insert(&db, org, "AttendanceMarked", &payload).await;
        let (bus, seen) = recording_bus(|| Ok(()));
        bus.process_batch(&db.pool).await.unwrap();
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(state(&db, id).await, (0, None, true, false));
    }

    #[tokio::test]
    async fn event_without_handlers_is_processed() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let id = insert(&db, org, "GroupCreated", &json!({"type": "GroupCreated"})).await;
        assert_eq!(
            EventBus::default().process_batch(&db.pool).await.unwrap(),
            1
        );
        assert_eq!(state(&db, id).await, (0, None, true, false));
    }

    #[tokio::test]
    async fn failing_handler_is_retried_and_then_marked_failed() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let id = insert(&db, org, "AttendanceMarked", &golden("AttendanceMarked")).await;
        let (bus, seen) = recording_bus(|| Err(AppError::domain("BOOM", "сбой")));

        bus.process_batch(&db.pool).await.unwrap();
        assert_eq!(
            state(&db, id).await,
            (1, Some("BOOM: сбой".into()), false, false)
        );
        assert_eq!(
            bus.process_batch(&db.pool).await.unwrap(),
            0,
            "повтор ещё не наступил"
        );

        sqlx::query(
            "UPDATE domain_events SET retry_count = $2, next_attempt_at = now() WHERE id = $1",
        )
        .bind(id)
        .bind(MAX_ATTEMPTS - 1)
        .execute(&db.pool)
        .await
        .unwrap();
        bus.process_batch(&db.pool).await.unwrap();
        assert_eq!(
            state(&db, id).await,
            (MAX_ATTEMPTS, Some("BOOM: сбой".into()), false, true)
        );
        assert_eq!(seen.lock().unwrap().len(), 2);
        sqlx::query("UPDATE domain_events SET next_attempt_at = now() WHERE id = $1")
            .bind(id)
            .execute(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            bus.process_batch(&db.pool).await.unwrap(),
            0,
            "неуспешное не выбирается"
        );
    }

    #[tokio::test]
    async fn payload_of_other_type_or_garbage_is_a_failure() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mismatch = insert(&db, org, "SessionCompleted", &golden("AttendanceMarked")).await;
        let garbage = insert(
            &db,
            org,
            "AttendanceMarked",
            &json!({"type": "AttendanceMarked"}),
        )
        .await;
        let (bus, seen) = recording_bus(|| Ok(()));
        assert_eq!(bus.process_batch(&db.pool).await.unwrap(), 2);
        assert!(seen.lock().unwrap().is_empty());
        for id in [mismatch, garbage] {
            let (count, error, processed, failed) = state(&db, id).await;
            assert_eq!((count, processed, failed), (1, false, false));
            assert!(error.is_some());
        }
        let (_, error, _, _) = state(&db, garbage).await;
        assert!(error.unwrap().contains("missing field"), "причина разбора");
    }

    #[tokio::test]
    async fn batch_is_limited() {
        let db = TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        for _ in 0..BATCH_SIZE + 1 {
            insert(&db, org, "GroupCreated", &json!({"type": "GroupCreated"})).await;
        }
        let bus = EventBus::default();
        assert_eq!(bus.process_batch(&db.pool).await.unwrap(), BATCH_SIZE);
        assert_eq!(bus.process_batch(&db.pool).await.unwrap(), 1);
    }
}
