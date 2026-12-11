//! Журнал посещаемости занятия — аналог `domain/attendance` (`AttendanceMark`, `SessionJournal`,
//! `DbSessionJournal`, `DbSessionJournals`, `SessionRoster`).
//!
//! Журнал запланированного занятия открыт; проведённого — закрыт, но отметки в нём правятся без переоткрытия;
//! отменённого — недоступен для изменений. Отметка публикует `AttendanceMarked` или `AttendanceChanged`
//! (списания по ним сверяет обработчик Kotlin, design.md, D12); аудита у отметок нет, как в Kotlin.
//!
//! Скоуп — организация и текущий филиал через группу занятия, как у карточки занятия (`domain::sessions`):
//! занятие другого филиала — `SESSION_NOT_FOUND` (в Kotlin — любое занятие организации). Журнал загружается с
//! блокировкой строки занятия, поэтому команды над одним журналом и проведение занятия идут по очереди. Блокировка —
//! `FOR NO KEY UPDATE`, как у `UPDATE` проведения: она не мешает ссылкам на занятие (`FOR KEY SHARE` проверки FK),
//! иначе воркер Kotlin, который держит строку отметки (`Participations.lock`) и вставляет `membership_debits`,
//! встал бы в дедлок с отметкой того же участника.

use std::collections::BTreeSet;

use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{AttendancePresence, ParticipationKind, SessionStatus};
use athletica_core::errors::AppError;
use athletica_core::ids::{AttendanceLabelId, ClientId, GroupId, OrgId, SessionId};
use i18n::attendance::{
    ATTENDANCE_CANNOT_REMOVE_REGULAR, ATTENDANCE_CANNOT_UNMARK_COMPLETED,
    ATTENDANCE_JOURNAL_CLOSED, ATTENDANCE_LABEL_ARCHIVED, ATTENDANCE_LABEL_NOT_APPLICABLE,
    ATTENDANCE_PARTICIPANT_ALREADY_EXISTS, ATTENDANCE_PARTICIPANT_NOT_FOUND,
    ATTENDANCE_SESSION_CANCELLED,
};
use i18n::clients::CLIENT_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::{PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::attendance_labels;
use crate::events::{self, DomainEvent, MarkSnapshot};

/// Отметка посещения: не отмечен (`presence` — `None`), пришёл или не пришёл (`AttendanceMark`).
/// Инварианты проверяет [`AttendanceMark::from`]: у неотмеченного нет меток, у отсутствия есть хотя бы одна.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AttendanceMark {
    /// Присутствие; `None` — участник не отмечен.
    presence: Option<AttendancePresence>,
    /// Метки, уточняющие отметку.
    label_ids: BTreeSet<AttendanceLabelId>,
}

impl AttendanceMark {
    /// Отметка из присутствия [presence] и меток [label_ids] (`AttendanceMark.from`): метки у неотмеченного —
    /// `ATTENDANCE_LABELS_WITHOUT_PRESENCE`, отсутствие без меток — `ATTENDANCE_ABSENCE_REQUIRES_LABEL`.
    pub fn from(
        presence: Option<AttendancePresence>,
        label_ids: &[AttendanceLabelId],
    ) -> Result<Self, AppError> {
        let label_ids: BTreeSet<_> = label_ids.iter().copied().collect();
        match presence {
            None => athletica_core::ensure!(
                label_ids.is_empty(),
                "ATTENDANCE_LABELS_WITHOUT_PRESENCE",
                "Метки можно назначить только отмеченному участнику"
            ),
            Some(AttendancePresence::Absent) => athletica_core::ensure!(
                !label_ids.is_empty(),
                "ATTENDANCE_ABSENCE_REQUIRES_LABEL",
                "Для отметки «не пришёл» укажите хотя бы одну метку"
            ),
            Some(AttendancePresence::Present) => {}
        }
        Ok(Self {
            presence,
            label_ids,
        })
    }

    /// Присутствие; `None` — участник не отмечен.
    pub fn presence(&self) -> Option<AttendancePresence> {
        self.presence
    }

    /// Метки отметки по возрастанию идентификатора.
    pub fn label_ids(&self) -> Vec<AttendanceLabelId> {
        self.label_ids.iter().copied().collect()
    }

    /// Отметка в виде, публикуемом в событиях (`toSnapshot`): метки по возрастанию, как `sortedBy { toString }`.
    pub fn snapshot(&self) -> MarkSnapshot {
        MarkSnapshot {
            presence: self.presence,
            label_ids: self.label_ids(),
        }
    }
}

/// Участник занятия: клиент, вид участия и отметка (`JournalParticipant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalParticipant {
    /// Клиент-участник.
    pub client_id: ClientId,
    /// Постоянный участник группы или разовый.
    pub kind: ParticipationKind,
    /// Текущая отметка.
    pub mark: AttendanceMark,
}

/// Журнал занятия — снимок на момент загрузки: после команды журнал загружается заново.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionJournal {
    /// Занятие.
    session_id: SessionId,
    /// Статус занятия.
    status: SessionStatus,
    /// Состав занятия по клиенту.
    participants: Vec<JournalParticipant>,
}

/// Строка состава занятия.
#[derive(sqlx::FromRow)]
struct RosterRow {
    /// Клиент.
    client_id: ClientId,
    /// Вид участия.
    kind: ParticipationKind,
    /// Присутствие.
    presence: Option<AttendancePresence>,
    /// Метки.
    label_ids: Vec<Uuid>,
}

/// Состав занятия [session_id] группы [group_id] на дату [date] со статусом [status] по клиенту
/// (`SessionRoster.load`).
///
/// Строка журнала создаётся лениво — при первой отметке или добавлении разового участника. Поэтому состав
/// запланированного занятия — строки журнала плюс клиенты с активной на дату занятия записью в группу, а
/// проведённого или отменённого — только строки журнала: провести занятие можно, лишь когда отмечены все.
pub(crate) async fn roster(
    tx: &mut PgConnection,
    session_id: SessionId,
    group_id: GroupId,
    date: Date,
    status: SessionStatus,
) -> Result<Vec<JournalParticipant>, AppError> {
    let rows: Vec<RosterRow> = sqlx::query_as(
        "SELECT a.client_id, a.kind, a.presence,
                ARRAY(SELECT l.label_id FROM session_attendance_labels l WHERE l.attendance_id = a.id) AS label_ids
           FROM session_attendance a
          WHERE a.session_id = $1
         UNION ALL
         SELECT e.client_id, 'regular'::attendance_kind, NULL::attendance_presence, '{}'::uuid[]
           FROM (SELECT DISTINCT client_id
                   FROM enrollments
                  WHERE group_id = $2
                    AND enrolled_at::date <= $3
                    AND (left_at IS NULL OR left_at::date >= $3)) e
          WHERE $4
            AND NOT EXISTS (SELECT 1 FROM session_attendance a
                             WHERE a.session_id = $1 AND a.client_id = e.client_id)
          ORDER BY client_id",
    )
    .bind(session_id)
    .bind(group_id)
    .bind(date.to_sqlx())
    .bind(status == SessionStatus::Scheduled)
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|row| {
            let label_ids: Vec<_> = row.label_ids.into_iter().map(AttendanceLabelId).collect();
            // в данных нарушенный инвариант отметки — ошибка программы, а не домена (`stored`)
            let mark = AttendanceMark::from(row.presence, &label_ids).map_err(|err| {
                AppError::Internal(anyhow::anyhow!(
                    "отметка {:?} {label_ids:?}: {err}",
                    row.presence
                ))
            })?;
            Ok(JournalParticipant {
                client_id: row.client_id,
                kind: row.kind,
                mark,
            })
        })
        .collect()
}

/// Строка занятия журнала.
#[derive(sqlx::FromRow)]
struct HeaderRow {
    /// Группа.
    group_id: GroupId,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Статус.
    status: SessionStatus,
}

/// Журнал занятия [session_id] текущего филиала организации [ctx] (`DbSessionJournals.byId`) с блокировкой
/// строки занятия (`FOR NO KEY UPDATE`) до конца транзакции; `SESSION_NOT_FOUND`, если занятия нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    session_id: SessionId,
) -> Result<SessionJournal, AppError> {
    let row: Option<HeaderRow> = sqlx::query_as(
        "SELECT s.group_id, s.date, s.status
           FROM sessions s
           JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
          WHERE s.id = $1 AND s.org_id = $2 AND g.branch_id = $3
            FOR NO KEY UPDATE OF s",
    )
    .bind(session_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let row = athletica_core::ensure_some!(row, "SESSION_NOT_FOUND", "Занятие не найдено");
    let participants = roster(tx, session_id, row.group_id, row.date.to_jiff(), row.status).await?;
    Ok(SessionJournal {
        session_id,
        status: row.status,
        participants,
    })
}

impl SessionJournal {
    /// Состав занятия по клиенту.
    pub fn participants(&self) -> &[JournalParticipant] {
        &self.participants
    }

    /// Ставит участнику [client_id] отметку [mark] в момент [now] (`mark`); событие — только если отметка
    /// изменилась. Ошибки по порядку Kotlin: `ATTENDANCE_SESSION_CANCELLED`, `ATTENDANCE_PARTICIPANT_NOT_FOUND`,
    /// `ATTENDANCE_CANNOT_UNMARK_COMPLETED`, `ATTENDANCE_LABEL_NOT_FOUND`, `ATTENDANCE_LABEL_NOT_APPLICABLE`,
    /// `ATTENDANCE_LABEL_ARCHIVED`.
    pub async fn mark(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut Transaction<'_, Postgres>,
        client_id: ClientId,
        mark: &AttendanceMark,
        now: Timestamp,
    ) -> Result<(), AppError> {
        self.ensure_not_cancelled(ctx)?;
        let participant = self.participant(ctx, client_id)?;
        athletica_core::ensure!(
            !(self.status == SessionStatus::Completed && mark.presence.is_none()),
            "ATTENDANCE_CANNOT_UNMARK_COMPLETED",
            ATTENDANCE_CANNOT_UNMARK_COMPLETED.get(ctx.lang)
        );
        if participant.mark == *mark {
            return Ok(());
        }
        ensure_labels_assignable(ctx, tx, mark, &participant.mark).await?;
        self.write(ctx, tx, participant, mark, now).await
    }

    /// Отмечает всех неотмеченных участников отсутствующими с меткой [label_id] в момент [now]
    /// (`markRemainingAbsent`); проставленные отметки не меняются.
    pub async fn mark_remaining_absent(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut Transaction<'_, Postgres>,
        label_id: AttendanceLabelId,
        now: Timestamp,
    ) -> Result<(), AppError> {
        self.ensure_not_cancelled(ctx)?;
        let absent = AttendanceMark::from(Some(AttendancePresence::Absent), &[label_id])?;
        ensure_labels_assignable(ctx, tx, &absent, &AttendanceMark::default()).await?;
        for participant in self
            .participants
            .iter()
            .filter(|it| it.mark.presence.is_none())
        {
            self.write(ctx, tx, participant, &absent, now).await?;
        }
        Ok(())
    }

    /// Добавляет клиента [client_id] разовым участником открытого журнала (`addOneTime`). Ошибки:
    /// `ATTENDANCE_SESSION_CANCELLED`, `ATTENDANCE_JOURNAL_CLOSED`, `ATTENDANCE_PARTICIPANT_ALREADY_EXISTS`,
    /// клиент не из организации — `CLIENT_NOT_FOUND`.
    pub async fn add_one_time(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        client_id: ClientId,
    ) -> Result<(), AppError> {
        self.ensure_open(ctx)?;
        athletica_core::ensure!(
            !self.participants.iter().any(|it| it.client_id == client_id),
            "ATTENDANCE_PARTICIPANT_ALREADY_EXISTS",
            ATTENDANCE_PARTICIPANT_ALREADY_EXISTS.get(ctx.lang)
        );
        let client: Option<ClientId> =
            sqlx::query_scalar("SELECT id FROM clients WHERE id = $1 AND org_id = $2")
                .bind(client_id)
                .bind(ctx.org_id)
                .fetch_optional(&mut *tx)
                .await?;
        athletica_core::ensure_some!(client, "CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang));
        sqlx::query(
            "INSERT INTO session_attendance (session_id, client_id, kind) VALUES ($1, $2, $3)",
        )
        .bind(self.session_id)
        .bind(client_id)
        .bind(ParticipationKind::OneTime)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// Убирает разового участника [client_id] из открытого журнала вместе с отметкой (`removeOneTime`). Ошибки:
    /// `ATTENDANCE_SESSION_CANCELLED`, `ATTENDANCE_JOURNAL_CLOSED`, `ATTENDANCE_PARTICIPANT_NOT_FOUND`,
    /// `ATTENDANCE_CANNOT_REMOVE_REGULAR`.
    pub async fn remove_one_time(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        client_id: ClientId,
    ) -> Result<(), AppError> {
        self.ensure_open(ctx)?;
        athletica_core::ensure!(
            self.participant(ctx, client_id)?.kind == ParticipationKind::OneTime,
            "ATTENDANCE_CANNOT_REMOVE_REGULAR",
            ATTENDANCE_CANNOT_REMOVE_REGULAR.get(ctx.lang)
        );
        sqlx::query("DELETE FROM session_attendance WHERE session_id = $1 AND client_id = $2")
            .bind(self.session_id)
            .bind(client_id)
            .execute(tx)
            .await?;
        Ok(())
    }

    /// Участник [client_id]; `ATTENDANCE_PARTICIPANT_NOT_FOUND`, если его нет в составе.
    fn participant(
        &self,
        ctx: &EmployeeCtx,
        client_id: ClientId,
    ) -> Result<&JournalParticipant, AppError> {
        let participant = self
            .participants
            .iter()
            .find(|it| it.client_id == client_id);
        Ok(athletica_core::ensure_some!(
            participant,
            "ATTENDANCE_PARTICIPANT_NOT_FOUND",
            ATTENDANCE_PARTICIPANT_NOT_FOUND.get(ctx.lang)
        ))
    }

    /// Отказ для отменённого занятия: его журнал аннулирован.
    fn ensure_not_cancelled(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        athletica_core::ensure!(
            self.status != SessionStatus::Cancelled,
            "ATTENDANCE_SESSION_CANCELLED",
            ATTENDANCE_SESSION_CANCELLED.get(ctx.lang)
        );
        Ok(())
    }

    /// Отказ, если журнал закрыт или аннулирован: состав меняется только у запланированного занятия.
    fn ensure_open(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        self.ensure_not_cancelled(ctx)?;
        athletica_core::ensure!(
            self.status == SessionStatus::Scheduled,
            "ATTENDANCE_JOURNAL_CLOSED",
            ATTENDANCE_JOURNAL_CLOSED.get(ctx.lang)
        );
        Ok(())
    }

    /// Сохраняет отметку [mark] участника [participant] в момент [now] (строка журнала создаётся при первой
    /// отметке) и публикует `AttendanceMarked` для неотмеченного или `AttendanceChanged`.
    async fn write(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut Transaction<'_, Postgres>,
        participant: &JournalParticipant,
        mark: &AttendanceMark,
        now: Timestamp,
    ) -> Result<(), AppError> {
        let attendance_id: Uuid = sqlx::query_scalar(
            "INSERT INTO session_attendance (session_id, client_id, kind, presence, marked_by, marked_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (session_id, client_id) DO UPDATE
                 SET presence = EXCLUDED.presence,
                     marked_by = EXCLUDED.marked_by,
                     marked_at = EXCLUDED.marked_at
             RETURNING id",
        )
        .bind(self.session_id)
        .bind(participant.client_id)
        .bind(participant.kind)
        .bind(mark.presence)
        .bind(ctx.employee.id)
        .bind(now.to_sqlx())
        .fetch_one(&mut **tx)
        .await?;
        sqlx::query("DELETE FROM session_attendance_labels WHERE attendance_id = $1")
            .bind(attendance_id)
            .execute(&mut **tx)
            .await?;
        let label_ids: Vec<Uuid> = mark.label_ids.iter().map(|it| it.0).collect();
        sqlx::query(
            "INSERT INTO session_attendance_labels (attendance_id, label_id)
             SELECT $1, l FROM unnest($2::uuid[]) AS l",
        )
        .bind(attendance_id)
        .bind(&label_ids)
        .execute(&mut **tx)
        .await?;
        let event = if participant.mark.presence.is_none() {
            DomainEvent::AttendanceMarked {
                session_id: self.session_id,
                client_id: participant.client_id,
                mark: mark.snapshot(),
                marked_by: ctx.employee.id,
            }
        } else {
            DomainEvent::AttendanceChanged {
                session_id: self.session_id,
                client_id: participant.client_id,
                previous: participant.mark.snapshot(),
                current: mark.snapshot(),
                changed_by: ctx.employee.id,
            }
        };
        events::publish(ctx.into(), tx, &event, now).await
    }
}

/// Проверяет, что метки отметки [mark] есть в организации, применимы к её состоянию и не в архиве; архивная
/// допустима, только если уже стоит на прежней отметке [previous] (`ensureLabelsAssignable`).
async fn ensure_labels_assignable(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    mark: &AttendanceMark,
    previous: &AttendanceMark,
) -> Result<(), AppError> {
    let Some(presence) = mark.presence else {
        return Ok(());
    };
    for label in attendance_labels::by_ids(ctx, tx, &mark.label_ids()).await? {
        athletica_core::ensure!(
            label.scope().applies_to(presence),
            "ATTENDANCE_LABEL_NOT_APPLICABLE",
            ATTENDANCE_LABEL_NOT_APPLICABLE.get(ctx.lang)
        );
        athletica_core::ensure!(
            !label.is_archived() || previous.label_ids.contains(&label.id()),
            "ATTENDANCE_LABEL_ARCHIVED",
            ATTENDANCE_LABEL_ARCHIVED.get(ctx.lang)
        );
    }
    Ok(())
}

/// Участие клиента в занятии по текущему состоянию журнала (`Participation`): основание списания абонемента.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participation {
    /// Занятие.
    pub session_id: SessionId,
    /// Клиент-участник.
    pub client_id: ClientId,
    /// Группа занятия; `None`, если группа удалена.
    pub group_id: Option<GroupId>,
    /// Дата занятия.
    pub session_date: Date,
    /// Занятие проведено.
    pub completed: bool,
    /// Отметка «пришёл».
    pub present: bool,
}

impl Participation {
    /// Должно ли за участие быть действующее списание: занятие проведено, отметка «пришёл», группа есть.
    pub fn should_be_debited(&self) -> bool {
        self.completed && self.present && self.group_id.is_some()
    }
}

/// Участие клиента [client_id] в занятии [session_id] организации [org_id] с блокировкой строки отметки до конца
/// транзакции (`Participations.lock`, `FOR UPDATE OF a`); `None` — клиента нет в журнале занятия. Блокировка
/// упорядочивает списание и погашение долга за одно участие. Скоуп — организация, как в Kotlin.
pub async fn lock_participation(
    org_id: OrgId,
    tx: &mut PgConnection,
    session_id: SessionId,
    client_id: ClientId,
) -> Result<Option<Participation>, AppError> {
    let row: Option<(Option<GroupId>, jiff_sqlx::Date, String, Option<String>)> = sqlx::query_as(
        "SELECT s.group_id, s.date, s.status::text, a.presence::text
         FROM session_attendance a
         JOIN sessions s ON s.id = a.session_id
         WHERE a.session_id = $1 AND a.client_id = $2 AND s.org_id = $3
         FOR UPDATE OF a",
    )
    .bind(session_id)
    .bind(client_id)
    .bind(org_id)
    .fetch_optional(tx)
    .await?;
    Ok(row.map(|(group_id, date, status, presence)| Participation {
        session_id,
        client_id,
        group_id,
        session_date: date.to_jiff(),
        completed: status == "completed",
        present: presence.as_deref() == Some("present"),
    }))
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::AttendanceLabelScope;
    use athletica_core::ids::{BranchId, HallId, OrgId};
    use athletica_core::testing::TestDb;
    use jiff::civil::{date, time};
    use serde_json::{Value, json};
    use sqlx::types::Json;

    use super::*;
    use crate::sessions;

    /// Организация в поясе Москвы с филиалом контекста, залом, группой и занятием 7 декабря 2026 в 10:00
    /// (07:00 UTC); автор запроса есть в `employees`.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        hall: HallId,
        group: GroupId,
        session: SessionId,
    }

    /// День занятия фикстуры.
    fn day() -> Date {
        date(2026, 12, 7)
    }

    /// Момент после начала занятия фикстуры.
    fn after_start() -> Timestamp {
        "2026-12-07T08:00:00Z".parse().unwrap()
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            db.insert_employee(&ctx).await.unwrap();
            sqlx::query("UPDATE organizations SET timezone = 'Europe/Moscow' WHERE id = $1")
                .bind(ctx.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
            let mut fixture = Self {
                db,
                ctx,
                hall: HallId::generate(),
                group: GroupId::generate(),
                session: SessionId::generate(),
            };
            fixture
                .branch(fixture.ctx.org_id, fixture.ctx.branch_id)
                .await;
            fixture.hall = fixture.hall_in(fixture.ctx.branch_id).await;
            fixture.group = fixture.group_in(fixture.ctx.branch_id).await;
            fixture.session = fixture.session_of(fixture.group).await;
            fixture
        }

        async fn branch(&self, org: OrgId, id: BranchId) {
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(org)
                .bind(format!("Филиал {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        async fn hall_in(&self, branch: BranchId) -> HallId {
            let id = HallId::generate();
            sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(branch)
                .bind(format!("Зал {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn group_in(&self, branch: BranchId) -> GroupId {
            let id = GroupId::generate();
            sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(branch)
                .bind(format!("Группа {id}"))
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Занятие группы [group] в день фикстуры с 10:00 до 11:00 в зале фикстуры.
        async fn session_of(&self, group: GroupId) -> SessionId {
            let id = SessionId::generate();
            sqlx::query(
                "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(group)
            .bind(day().to_sqlx())
            .bind(time(10, 0, 0, 0).to_sqlx())
            .bind(time(11, 0, 0, 0).to_sqlx())
            .bind(self.hall)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn client_of(&self, org: OrgId, name: &str) -> ClientId {
            let id = ClientId::generate();
            sqlx::query(
                "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')",
            )
            .bind(id)
            .bind(org)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn client(&self, name: &str) -> ClientId {
            self.client_of(self.ctx.org_id, name).await
        }

        /// Запись клиента [client] в группу фикстуры с [from] по [to] (полдень по UTC).
        async fn enroll(&self, client: ClientId, from: Date, to: Option<Date>) {
            let noon = |it: Date| format!("{it}T12:00:00Z");
            sqlx::query(
                "INSERT INTO enrollments (client_id, group_id, enrolled_at, left_at)
                 VALUES ($1, $2, $3::timestamptz, $4::timestamptz)",
            )
            .bind(client)
            .bind(self.group)
            .bind(noon(from))
            .bind(to.map(noon))
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        /// Постоянный участник [name]: записан в группу задолго до занятия.
        async fn member(&self, name: &str) -> ClientId {
            let id = self.client(name).await;
            self.enroll(id, date(2026, 1, 1), None).await;
            id
        }

        async fn label_of(
            &self,
            org: OrgId,
            scope: AttendanceLabelScope,
            archived: bool,
        ) -> AttendanceLabelId {
            let id = AttendanceLabelId::generate();
            sqlx::query(
                "INSERT INTO attendance_labels (id, org_id, name, scope, position, archived_at)
                 VALUES ($1, $2, $3, $4, 1, CASE WHEN $5 THEN '2026-01-01T00:00:00Z'::timestamptz END)",
            )
            .bind(id)
            .bind(org)
            .bind(format!("Метка {id}"))
            .bind(scope)
            .bind(archived)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn label(&self, scope: AttendanceLabelScope) -> AttendanceLabelId {
            self.label_of(self.ctx.org_id, scope, false).await
        }

        async fn set_status(&self, status: &str) {
            sqlx::query("UPDATE sessions SET status = $2::session_status WHERE id = $1")
                .bind(self.session)
                .bind(status)
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        /// Журнал занятия фикстуры по текущему состоянию базы.
        async fn journal(&self) -> SessionJournal {
            let mut conn = self.db.pool.acquire().await.unwrap();
            by_id(&self.ctx, &mut conn, self.session).await.unwrap()
        }

        /// Ставит отметку [presence] с метками [labels] клиенту [client] в своей транзакции.
        async fn mark(
            &self,
            client: ClientId,
            presence: Option<AttendancePresence>,
            labels: &[AttendanceLabelId],
        ) -> Result<(), AppError> {
            let mark = AttendanceMark::from(presence, labels)?;
            let mut tx = self.db.pool.begin().await.unwrap();
            by_id(&self.ctx, &mut tx, self.session)
                .await?
                .mark(&self.ctx, &mut tx, client, &mark, after_start())
                .await?;
            tx.commit().await.unwrap();
            Ok(())
        }

        async fn present(&self, client: ClientId) {
            self.mark(client, Some(AttendancePresence::Present), &[])
                .await
                .unwrap();
        }

        /// Проводит занятие фикстуры в момент [now] в своей транзакции.
        async fn complete(&self, now: Timestamp) -> Result<(), AppError> {
            let mut tx = self.db.pool.begin().await.unwrap();
            sessions::by_id(&self.ctx, &mut tx, self.session)
                .await?
                .complete(&self.ctx, &mut tx, now)
                .await?;
            tx.commit().await.unwrap();
            Ok(())
        }

        /// События outbox по порядку записи: тип и payload.
        async fn events(&self) -> Vec<(String, Value)> {
            sqlx::query_as::<_, (String, Json<Value>)>(
                "SELECT event_type, payload FROM domain_events ORDER BY id",
            )
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
            .into_iter()
            .map(|(kind, payload)| (kind, payload.0))
            .collect()
        }

        /// Строка журнала клиента [client]: присутствие и метки.
        async fn stored(&self, client: ClientId) -> Option<(Option<String>, Vec<Uuid>)> {
            sqlx::query_as(
                "SELECT a.presence::text,
                        ARRAY(SELECT l.label_id FROM session_attendance_labels l
                               WHERE l.attendance_id = a.id ORDER BY l.label_id)
                   FROM session_attendance a WHERE a.session_id = $1 AND a.client_id = $2",
            )
            .bind(self.session)
            .bind(client)
            .fetch_optional(&self.db.pool)
            .await
            .unwrap()
        }
    }

    fn present() -> Option<AttendancePresence> {
        Some(AttendancePresence::Present)
    }

    fn absent() -> Option<AttendancePresence> {
        Some(AttendancePresence::Absent)
    }

    fn kinds(journal: &SessionJournal) -> Vec<(ClientId, ParticipationKind)> {
        journal
            .participants()
            .iter()
            .map(|it| (it.client_id, it.kind))
            .collect()
    }

    #[test]
    fn mark_invariants_are_checked_on_creation() {
        let label = AttendanceLabelId::generate();
        let error = AttendanceMark::from(absent(), &[]).unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_ABSENCE_REQUIRES_LABEL");
        let error = AttendanceMark::from(None, &[label]).unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABELS_WITHOUT_PRESENCE");
        assert_eq!(
            AttendanceMark::from(None, &[]).unwrap(),
            AttendanceMark::default()
        );
        let mark = AttendanceMark::from(absent(), &[label, label]).unwrap();
        assert_eq!(mark.label_ids(), vec![label]);
        assert!(AttendanceMark::from(present(), &[]).is_ok());
    }

    #[tokio::test]
    async fn regular_participants_are_enrolled_on_session_date() {
        let fixture = Fixture::new().await;
        let member = fixture.member("Постоянный").await;
        let left = fixture.client("Ушёл").await;
        fixture
            .enroll(left, date(2026, 1, 1), Some(date(2026, 12, 6)))
            .await;
        let later = fixture.client("Записан позже").await;
        fixture.enroll(later, date(2026, 12, 8), None).await;
        let last_day = fixture.client("Ушёл в день занятия").await;
        fixture
            .enroll(last_day, date(2026, 1, 1), Some(day()))
            .await;
        let guest = fixture.client("Разовый").await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        fixture
            .journal()
            .await
            .add_one_time(&fixture.ctx, &mut tx, guest)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let mut expected = vec![
            (member, ParticipationKind::Regular),
            (last_day, ParticipationKind::Regular),
            (guest, ParticipationKind::OneTime),
        ];
        expected.sort_by_key(|it| it.0);
        assert_eq!(kinds(&fixture.journal().await), expected);
        assert!(
            fixture
                .journal()
                .await
                .participants()
                .iter()
                .all(|it| it.mark.presence().is_none())
        );
    }

    #[tokio::test]
    async fn marks_publish_marked_then_changed_and_same_mark_publishes_nothing() {
        let fixture = Fixture::new().await;
        let client = fixture.member("Анна").await;
        let late = fixture.label(AttendanceLabelScope::Present).await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;

        fixture.mark(client, present(), &[late]).await.unwrap();
        assert_eq!(
            fixture.stored(client).await,
            Some((Some("present".into()), vec![late.0]))
        );
        fixture.mark(client, present(), &[late]).await.unwrap();
        fixture.mark(client, absent(), &[sick]).await.unwrap();
        assert_eq!(
            fixture.stored(client).await,
            Some((Some("absent".into()), vec![sick.0]))
        );
        let marked_at: Option<jiff_sqlx::Timestamp> =
            sqlx::query_scalar("SELECT marked_at FROM session_attendance WHERE client_id = $1")
                .bind(client)
                .fetch_one(&fixture.db.pool)
                .await
                .unwrap();
        assert_eq!(marked_at.map(|it| it.to_jiff()), Some(after_start()));

        let by = fixture.ctx.employee.id;
        let session = fixture.session;
        assert_eq!(
            fixture.events().await,
            vec![
                (
                    "AttendanceMarked".into(),
                    json!({
                        "type": "AttendanceMarked", "sessionId": session, "clientId": client,
                        "mark": {"presence": "PRESENT", "labelIds": [late]}, "markedBy": by,
                    })
                ),
                (
                    "AttendanceChanged".into(),
                    json!({
                        "type": "AttendanceChanged", "sessionId": session, "clientId": client,
                        "previous": {"presence": "PRESENT", "labelIds": [late]},
                        "current": {"presence": "ABSENT", "labelIds": [sick]}, "changedBy": by,
                    })
                ),
            ]
        );
    }

    #[tokio::test]
    async fn labels_are_checked_against_scope_archive_and_organization() {
        let fixture = Fixture::new().await;
        let client = fixture.member("Анна").await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;
        let any = fixture.label(AttendanceLabelScope::Any).await;
        let archived = fixture
            .label_of(fixture.ctx.org_id, AttendanceLabelScope::Absent, true)
            .await;
        let other_org = fixture.db.ctx().await.unwrap().org_id;
        let foreign = fixture
            .label_of(other_org, AttendanceLabelScope::Any, false)
            .await;

        let error = fixture.mark(client, present(), &[sick]).await.unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_NOT_APPLICABLE");
        let error = fixture
            .mark(client, absent(), &[archived])
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_ARCHIVED");
        let error = fixture
            .mark(client, present(), &[foreign])
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_NOT_FOUND");
        assert_eq!(fixture.stored(client).await, None);

        // архивная метка остаётся на проставленной отметке, пока её не снимут
        sqlx::query("UPDATE attendance_labels SET archived_at = NULL WHERE id = $1")
            .bind(archived)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        fixture.mark(client, absent(), &[archived]).await.unwrap();
        sqlx::query(
            "UPDATE attendance_labels SET archived_at = '2026-01-01T00:00:00Z' WHERE id = $1",
        )
        .bind(archived)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        fixture
            .mark(client, absent(), &[archived, any])
            .await
            .unwrap();
        let mut expected = vec![archived.0, any.0];
        expected.sort();
        assert_eq!(
            fixture.stored(client).await,
            Some((Some("absent".into()), expected))
        );
    }

    #[tokio::test]
    async fn mark_of_client_outside_roster_is_rejected() {
        let fixture = Fixture::new().await;
        let stranger = fixture.client("Не в группе").await;
        let error = fixture.mark(stranger, present(), &[]).await.unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_PARTICIPANT_NOT_FOUND");
    }

    #[tokio::test]
    async fn one_time_participants_are_added_and_removed_only_in_open_journal() {
        let fixture = Fixture::new().await;
        let member = fixture.member("Постоянный").await;
        let guest = fixture.client("Разовый").await;
        let foreign = fixture
            .client_of(fixture.db.ctx().await.unwrap().org_id, "Чужой")
            .await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let journal = fixture.journal().await;
        let error = journal
            .add_one_time(&fixture.ctx, &mut tx, member)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_PARTICIPANT_ALREADY_EXISTS");
        let error = journal
            .add_one_time(&fixture.ctx, &mut tx, foreign)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "CLIENT_NOT_FOUND");
        journal
            .add_one_time(&fixture.ctx, &mut tx, guest)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        fixture.present(guest).await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let journal = by_id(&fixture.ctx, &mut tx, fixture.session).await.unwrap();
        let error = journal
            .remove_one_time(&fixture.ctx, &mut tx, member)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_CANNOT_REMOVE_REGULAR");
        journal
            .remove_one_time(&fixture.ctx, &mut tx, guest)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(fixture.stored(guest).await, None);
        assert_eq!(
            kinds(&fixture.journal().await),
            vec![(member, ParticipationKind::Regular)]
        );

        for (status, code) in [
            ("completed", "ATTENDANCE_JOURNAL_CLOSED"),
            ("cancelled", "ATTENDANCE_SESSION_CANCELLED"),
        ] {
            fixture.set_status(status).await;
            let mut tx = fixture.db.pool.begin().await.unwrap();
            let journal = by_id(&fixture.ctx, &mut tx, fixture.session).await.unwrap();
            let error = journal
                .add_one_time(&fixture.ctx, &mut tx, guest)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code, "{status}");
            let error = journal
                .remove_one_time(&fixture.ctx, &mut tx, guest)
                .await
                .unwrap_err();
            assert_eq!(error.code(), code, "{status}");
        }
    }

    #[tokio::test]
    async fn remaining_absent_touches_only_unmarked() {
        let fixture = Fixture::new().await;
        let came = fixture.member("Пришёл").await;
        let missing = fixture.member("Не отмечен").await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;
        let late = fixture.label(AttendanceLabelScope::Present).await;
        fixture.present(came).await;

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let journal = by_id(&fixture.ctx, &mut tx, fixture.session).await.unwrap();
        let error = journal
            .mark_remaining_absent(&fixture.ctx, &mut tx, late, after_start())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_LABEL_NOT_APPLICABLE");
        journal
            .mark_remaining_absent(&fixture.ctx, &mut tx, sick, after_start())
            .await
            .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(
            fixture.stored(came).await,
            Some((Some("present".into()), vec![]))
        );
        assert_eq!(
            fixture.stored(missing).await,
            Some((Some("absent".into()), vec![sick.0]))
        );
        let kinds: Vec<String> = fixture.events().await.into_iter().map(|it| it.0).collect();
        assert_eq!(kinds, ["AttendanceMarked", "AttendanceMarked"]);
    }

    #[tokio::test]
    async fn completed_journal_is_frozen_but_marks_are_editable() {
        let fixture = Fixture::new().await;
        let client = fixture.member("Анна").await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;
        fixture.present(client).await;
        fixture.complete(after_start()).await.unwrap();

        // запись задним числом и выход из группы не меняют состав проведённого занятия
        let late = fixture.client("Записан задним числом").await;
        fixture.enroll(late, date(2026, 1, 1), None).await;
        sqlx::query("UPDATE enrollments SET left_at = '2026-01-02T00:00:00Z' WHERE client_id = $1")
            .bind(client)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        assert_eq!(
            kinds(&fixture.journal().await),
            vec![(client, ParticipationKind::Regular)]
        );

        fixture.mark(client, absent(), &[sick]).await.unwrap();
        let error = fixture.mark(client, None, &[]).await.unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_CANNOT_UNMARK_COMPLETED");
        let status: SessionStatus = sqlx::query_scalar("SELECT status FROM sessions WHERE id = $1")
            .bind(fixture.session)
            .fetch_one(&fixture.db.pool)
            .await
            .unwrap();
        assert_eq!(status, SessionStatus::Completed);
    }

    #[tokio::test]
    async fn cancelled_journal_is_unavailable() {
        let fixture = Fixture::new().await;
        let client = fixture.member("Анна").await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;
        fixture.set_status("cancelled").await;
        let error = fixture.mark(client, present(), &[]).await.unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_SESSION_CANCELLED");
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let error = fixture
            .journal()
            .await
            .mark_remaining_absent(&fixture.ctx, &mut tx, sick, after_start())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "ATTENDANCE_SESSION_CANCELLED");
    }

    #[tokio::test]
    async fn journal_of_other_branch_or_organization_is_not_found() {
        let fixture = Fixture::new().await;
        let other_branch = BranchId::generate();
        fixture.branch(fixture.ctx.org_id, other_branch).await;
        let group = fixture.group_in(other_branch).await;
        let session = fixture.session_of(group).await;
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let error = by_id(&fixture.ctx, &mut conn, session).await.unwrap_err();
        assert_eq!(error.to_string(), "SESSION_NOT_FOUND: Занятие не найдено");

        let stranger = fixture.db.ctx().await.unwrap();
        let stranger = EmployeeCtx {
            branch_id: fixture.ctx.branch_id,
            ..stranger
        };
        let error = by_id(&stranger, &mut conn, fixture.session)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_NOT_FOUND");
    }

    #[tokio::test]
    async fn journal_lock_does_not_block_references_to_session() {
        let fixture = Fixture::new().await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        by_id(&fixture.ctx, &mut tx, fixture.session).await.unwrap();

        // ссылка на занятие, как `membership_debits` воркера списаний: проверка FK берёт `FOR KEY SHARE`
        let mut other = fixture.db.pool.begin().await.unwrap();
        sqlx::query("SET LOCAL lock_timeout = '2s'")
            .execute(&mut *other)
            .await
            .unwrap();
        sqlx::query("INSERT INTO session_overdue_tasks (session_id, org_id) VALUES ($1, $2)")
            .bind(fixture.session)
            .bind(fixture.ctx.org_id)
            .execute(&mut *other)
            .await
            .unwrap();
        other.rollback().await.unwrap();
        tx.rollback().await.unwrap();
    }

    #[tokio::test]
    async fn complete_publishes_final_roster_and_writes_audit() {
        let fixture = Fixture::new().await;
        let came = fixture.member("Пришёл").await;
        let missing = fixture.member("Не пришёл").await;
        let sick = fixture.label(AttendanceLabelScope::Absent).await;
        let any = fixture.label(AttendanceLabelScope::Any).await;
        fixture.present(came).await;

        let error = fixture.complete(after_start()).await.unwrap_err();
        assert_eq!(error.code(), "SESSION_JOURNAL_INCOMPLETE");

        let mut tx = fixture.db.pool.begin().await.unwrap();
        fixture
            .journal()
            .await
            .mark_remaining_absent(&fixture.ctx, &mut tx, sick, after_start())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        fixture.mark(missing, absent(), &[sick, any]).await.unwrap();
        sqlx::query("DELETE FROM domain_events")
            .execute(&fixture.db.pool)
            .await
            .unwrap();

        fixture.complete(after_start()).await.unwrap();

        let (status, completed_at): (SessionStatus, Option<jiff_sqlx::Timestamp>) =
            sqlx::query_as("SELECT status, completed_at FROM sessions WHERE id = $1")
                .bind(fixture.session)
                .fetch_one(&fixture.db.pool)
                .await
                .unwrap();
        assert_eq!(
            (status, completed_at.map(|it| it.to_jiff())),
            (SessionStatus::Completed, Some(after_start()))
        );
        let mut labels = vec![sick, any];
        labels.sort();
        let mut participants = vec![
            (
                came,
                json!({"clientId": came, "kind": "REGULAR", "presence": "PRESENT", "labelIds": []}),
            ),
            (
                missing,
                json!({"clientId": missing, "kind": "REGULAR", "presence": "ABSENT", "labelIds": labels}),
            ),
        ];
        participants.sort_by_key(|it| it.0);
        assert_eq!(
            fixture.events().await,
            vec![(
                "SessionCompleted".into(),
                json!({
                    "type": "SessionCompleted", "sessionId": fixture.session, "groupId": fixture.group,
                    "date": "2026-12-07",
                    "participants": participants.into_iter().map(|it| it.1).collect::<Vec<_>>(),
                    "completedBy": fixture.ctx.employee.id,
                })
            )]
        );
        let audit: Json<Value> = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE entity_type = 'session' AND entity_id = $1 AND action_type = 'update'",
        )
        .bind(fixture.session.0)
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap();
        assert_eq!(audit.0["status"], "completed");
    }

    #[tokio::test]
    async fn complete_requires_started_scheduled_session() {
        let fixture = Fixture::new().await;
        // 10:00 по Москве — 07:00 UTC
        let error = fixture
            .complete("2026-12-07T06:59:59Z".parse().unwrap())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_NOT_STARTED");
        fixture
            .complete("2026-12-07T07:00:00Z".parse().unwrap())
            .await
            .unwrap();

        let error = fixture.complete(after_start()).await.unwrap_err();
        assert_eq!(error.code(), "SESSION_CANNOT_COMPLETE");

        fixture.set_status("cancelled").await;
        let error = fixture.complete(after_start()).await.unwrap_err();
        assert_eq!(error.code(), "SESSION_CANNOT_COMPLETE");
    }

    #[tokio::test]
    async fn stale_session_does_not_complete_twice() {
        let fixture = Fixture::new().await;
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let stale = sessions::by_id(&fixture.ctx, &mut tx, fixture.session)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        fixture.complete(after_start()).await.unwrap();

        let mut tx = fixture.db.pool.begin().await.unwrap();
        let error = stale
            .complete(&fixture.ctx, &mut tx, after_start())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_CANNOT_COMPLETE");
        drop(tx);
        let completed: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM domain_events WHERE event_type = 'SessionCompleted'",
        )
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap();
        assert_eq!(completed, 1);
    }
}
