//! Доменные события — outbox `domain_events` (аналог `DomainEvent` и `DomainEventBus.publish`).
//!
//! Событие пишется в транзакции изменения; обрабатывает его воркер Kotlin (`DomainEventWorker`), пока воркеры
//! не переведены (design.md, D12). Поэтому формат — как у kotlinx: `payload` с дискриминатором `type`
//! (`@SerialName`) и полями в camelCase, `event_type` — простое имя класса, по которому `DomainEventBus`
//! находит обработчики; организация — в колонке `org_id`, а не в `payload`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, GroupId, SessionId};
use athletica_core::time::LocalDate;
use serde::Serialize;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Доменное событие (`sealed interface DomainEvent`); вариант — подтип Kotlin с тем же именем.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum DomainEvent {
    /// Занятие отменено; его отметки перестают учитываться (`SessionCancelled`).
    #[serde(rename_all = "camelCase")]
    SessionCancelled {
        /// Занятие.
        session_id: SessionId,
        /// Группа занятия.
        group_id: GroupId,
        /// Дата занятия.
        date: LocalDate,
        /// Сотрудник, отменивший занятие.
        cancelled_by: EmployeeId,
    },
}

impl DomainEvent {
    /// Имя класса события Kotlin — колонка `event_type` (`event::class.simpleName`).
    pub fn event_type(&self) -> &'static str {
        match self {
            Self::SessionCancelled { .. } => "SessionCancelled",
        }
    }
}

/// Записывает событие [event] организации [ctx] в outbox в транзакции [tx] (`DomainEventBus.publish`).
pub async fn publish(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    event: &DomainEvent,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::now_v7())
    .bind(ctx.org_id)
    .bind(event.event_type())
    .bind(Json(event))
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;
    use jiff::civil::date;
    use serde_json::{Value, json};

    use super::*;

    #[tokio::test]
    async fn session_cancelled_is_written_as_kotlin_writes_it() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let (session, group) = (SessionId::generate(), GroupId::generate());
        let event = DomainEvent::SessionCancelled {
            session_id: session,
            group_id: group,
            date: LocalDate(date(2026, 12, 7)),
            cancelled_by: ctx.employee.id,
        };
        let mut tx = db.pool.begin().await.unwrap();
        publish(&ctx, &mut tx, &event).await.unwrap();
        tx.commit().await.unwrap();

        let (org_id, event_type, payload, processed): (Uuid, String, Json<Value>, bool) =
            sqlx::query_as(
                "SELECT org_id, event_type, payload, processed_at IS NOT NULL FROM domain_events",
            )
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(
            (org_id, event_type.as_str(), processed),
            (ctx.org_id.0, "SessionCancelled", false)
        );
        // payload kotlinx `Json.encodeToString<DomainEvent>(SessionCancelled(…))`
        assert_eq!(
            payload.0,
            json!({
                "type": "SessionCancelled",
                "sessionId": session,
                "groupId": group,
                "date": "2026-12-07",
                "cancelledBy": ctx.employee.id,
            })
        );
    }
}
