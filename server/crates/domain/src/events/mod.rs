//! Доменные события — outbox `domain_events` (аналог `DomainEvent` и `DomainEventBus.publish`).
//!
//! Событие пишется в транзакции изменения; обрабатывает его воркер Kotlin (`DomainEventWorker`), пока Rust-воркеры
//! не включены (design.md, D12; очередь — [`outbox`], воркер — `server::workers`). Поэтому формат — как у kotlinx: `payload` с дискриминатором `type`
//! (`@SerialName`) и полями в camelCase, `event_type` — простое имя класса, по которому `DomainEventBus`
//! находит обработчики; организация — в колонке `org_id`, а не в `payload`.

use athletica_core::auth::Actor;
use athletica_core::enums::{AttendancePresence, ParticipationKind};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    AttendanceLabelId, ClientId, EmployeeId, GroupId, MembershipId, SessionId,
};
use athletica_core::time::LocalDate;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::business_processes::{EventType, bindings};

pub mod outbox;

#[cfg(test)]
mod process_tests;

/// Доменное событие с дискриминатором типа в outbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DomainEvent {
    /// Истёк срок действия абонемента.
    #[serde(rename_all = "camelCase")]
    MembershipExpired {
        /// Абонемент.
        membership_id: MembershipId,
    },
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
    /// Неотмеченному участнику занятия поставлена отметка (`AttendanceMarked`).
    #[serde(rename_all = "camelCase")]
    AttendanceMarked {
        /// Занятие.
        session_id: SessionId,
        /// Участник.
        client_id: ClientId,
        /// Поставленная отметка.
        mark: MarkSnapshot,
        /// Сотрудник, поставивший отметку.
        marked_by: EmployeeId,
    },
    /// Ранее проставленная отметка изменена — в открытом журнале или после проведения (`AttendanceChanged`).
    #[serde(rename_all = "camelCase")]
    AttendanceChanged {
        /// Занятие.
        session_id: SessionId,
        /// Участник.
        client_id: ClientId,
        /// Отметка до изменения.
        previous: MarkSnapshot,
        /// Отметка после изменения.
        current: MarkSnapshot,
        /// Сотрудник, изменивший отметку.
        changed_by: EmployeeId,
    },
    /// Занятие проведено, журнал закрыт; несёт итоговый состав (`SessionCompleted`).
    #[serde(rename_all = "camelCase")]
    SessionCompleted {
        /// Занятие.
        session_id: SessionId,
        /// Группа занятия.
        group_id: GroupId,
        /// Дата занятия.
        date: LocalDate,
        /// Итоговый состав с отметками.
        participants: Vec<CompletedParticipant>,
        /// Сотрудник, проведший занятие.
        completed_by: EmployeeId,
    },
}

/// Отметка участника в событии (`AttendanceMarkSnapshot`): присутствие (`None` — не отмечен, в JSON — `null`)
/// и метки по возрастанию идентификатора.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkSnapshot {
    /// Присутствие.
    pub presence: Option<AttendancePresence>,
    /// Метки.
    pub label_ids: Vec<AttendanceLabelId>,
}

/// Участник проведённого занятия с итоговой отметкой (`CompletedParticipant`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedParticipant {
    /// Клиент.
    pub client_id: ClientId,
    /// Вид участия.
    pub kind: ParticipationKind,
    /// Итоговое присутствие.
    pub presence: AttendancePresence,
    /// Итоговые метки по возрастанию идентификатора.
    pub label_ids: Vec<AttendanceLabelId>,
}

impl DomainEvent {
    /// Имя события в колонке `event_type`; прежние имена сохранены для подписчиков Kotlin.
    pub fn event_type(&self) -> &'static str {
        match self {
            Self::MembershipExpired { .. } => "MembershipExpired",
            Self::SessionCancelled { .. } => "SessionCancelled",
            Self::AttendanceMarked { .. } => "AttendanceMarked",
            Self::AttendanceChanged { .. } => "AttendanceChanged",
            Self::SessionCompleted { .. } => "SessionCompleted",
        }
    }

    /// Тип события для выбора активного назначения бизнес-процесса.
    fn process_event_type(&self) -> Option<EventType> {
        match self {
            Self::MembershipExpired { .. } => Some(EventType::MembershipExpired),
            Self::SessionCancelled { .. }
            | Self::AttendanceMarked { .. }
            | Self::AttendanceChanged { .. }
            | Self::SessionCompleted { .. } => None,
        }
    }
}

/// Записывает событие [event] организации [actor] и запуск активного процесса в транзакции [tx].
/// Момент [now] задаёт время создания и готовности запуска.
pub async fn publish(
    actor: Actor<'_>,
    tx: &mut Transaction<'_, Postgres>,
    event: &DomainEvent,
    now: Timestamp,
) -> Result<(), AppError> {
    let org_id = actor.org_id();
    let version = match event.process_event_type() {
        Some(event_type) => bindings::lock_for_event(tx, org_id, event_type).await?,
        None => None,
    };
    let event_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO domain_events (id, org_id, event_type, payload) VALUES ($1, $2, $3, $4)",
    )
    .bind(event_id)
    .bind(org_id)
    .bind(event.event_type())
    .bind(Json(event))
    .execute(&mut **tx)
    .await?;
    if let Some(version) = version {
        let result = sqlx::query(
            "INSERT INTO business_process_runs
                (org_id, source_event_id, process_id, version_id, state, current_node_id,
                 created_at)
             SELECT org_id, $2, process_id, id, 'READY', start_node_id, $4
             FROM business_process_versions WHERE org_id = $1 AND id = $3",
        )
        .bind(org_id)
        .bind(event_id)
        .bind(version)
        .bind(now.to_sqlx())
        .execute(&mut **tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Active business process version {version} missing for organization {org_id}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;
    use jiff::civil::date;
    use serde_json::{Value, json};

    use super::*;

    /// Идентификатор эталона `testdata/events` с последней цифрой [n].
    fn id(n: u8) -> Uuid {
        format!("0190a1b2-c3d4-7e5f-8a9b-00000000000{n}")
            .parse()
            .unwrap()
    }

    /// Эталон payload события [name] из `testdata/events` — его же разбирает `RustEventPayloadsTest` Kotlin.
    fn golden(name: &str) -> Value {
        let path = format!("{}/testdata/events/{name}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn attendance_events_match_kotlin_golden_payloads() {
        let present = MarkSnapshot {
            presence: Some(AttendancePresence::Present),
            label_ids: vec![AttendanceLabelId(id(5))],
        };
        let absent = MarkSnapshot {
            presence: Some(AttendancePresence::Absent),
            label_ids: vec![AttendanceLabelId(id(5)), AttendanceLabelId(id(6))],
        };
        let unmarked = MarkSnapshot {
            presence: None,
            label_ids: vec![],
        };
        let events = [
            DomainEvent::SessionCompleted {
                session_id: SessionId(id(1)),
                group_id: GroupId(id(2)),
                date: LocalDate(date(2026, 12, 7)),
                participants: vec![
                    CompletedParticipant {
                        client_id: ClientId(id(3)),
                        kind: ParticipationKind::Regular,
                        presence: AttendancePresence::Present,
                        label_ids: vec![],
                    },
                    CompletedParticipant {
                        client_id: ClientId(id(4)),
                        kind: ParticipationKind::OneTime,
                        presence: AttendancePresence::Absent,
                        label_ids: absent.label_ids.clone(),
                    },
                ],
                completed_by: EmployeeId(id(7)),
            },
            DomainEvent::AttendanceMarked {
                session_id: SessionId(id(1)),
                client_id: ClientId(id(3)),
                mark: present,
                marked_by: EmployeeId(id(7)),
            },
            DomainEvent::AttendanceChanged {
                session_id: SessionId(id(1)),
                client_id: ClientId(id(4)),
                previous: absent,
                current: unmarked,
                changed_by: EmployeeId(id(7)),
            },
        ];
        for event in events {
            let name = event.event_type();
            assert_eq!(
                serde_json::to_value(&event).unwrap(),
                golden(name),
                "{name}"
            );
        }
    }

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
        publish(
            Actor::Employee(&ctx),
            &mut tx,
            &event,
            "2026-12-07T08:00:00Z".parse().unwrap(),
        )
        .await
        .unwrap();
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
