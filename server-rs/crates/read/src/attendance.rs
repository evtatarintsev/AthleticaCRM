//! Посещаемость — аналог `read/attendance` (`DbSessionJournalView`, `DbClientAttendanceView`,
//! `DbGroupAttendanceView`) и `read/sessions/DbSessionDebitPreviewView`.
//!
//! Журнал и предпросмотр списаний — занятия текущего филиала (через группу занятия), как карточка занятия;
//! сводка группы — группы текущего филиала, как карточка группы. История клиента — по всей организации, как в
//! Kotlin: ссылки из неё на занятия других филиалов открывают `SESSION_NOT_FOUND` (решение,
//! server-rs/README.md, раздел 4 часть c).

use api::generated::models::{
    AttendanceSessionSchema, ClientAttendanceItemSchema, ClientAttendanceResponse,
    DebitFreezeSchema, DebitMembershipSchema, GroupAttendanceResponse, GroupAttendanceRowSchema,
    JournalParticipantSchema, ParticipantDebitSchema, ParticipantDebitStateSchema,
    ParticipantDebitStateSchemaDebited, ParticipantDebitStateSchemaNoMembership,
    ParticipantDebitStateSchemaNotDebited, ParticipantDebitStateSchemaWillDebit,
    ScheduleCoachSchema, ScheduleGroupSchema, ScheduleHallSchema, SessionDebitPreviewResponse,
    SessionJournalResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{AttendancePresence, SessionStatus};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, GroupId, HallId, MembershipId, SessionId};
use athletica_core::time::{LocalDate, LocalTime};
use i18n::attendance::SESSION_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::session_sql::COACHES_JSON;

/// Метки строки журнала `a` — JSON-массив в форме `AttendanceLabelSchema` в порядке справочника
/// (`AttendanceSql.labelsJson`); у участника без строки журнала (`a.id IS NULL`) — пустой массив.
fn labels_json(alias: &str) -> String {
    format!(
        "(SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'id', l.id, 'name', l.name, 'scope', upper(l.scope::text),
                    'position', l.position, 'isArchived', l.archived_at IS NOT NULL
                ) ORDER BY l.position, l.name), '[]'::jsonb)
           FROM session_attendance_labels sal
           JOIN attendance_labels l ON l.id = sal.label_id
          WHERE sal.attendance_id = {alias}.id)"
    )
}

/// Занятие `s` текущего филиала: условие `WHERE` над `sessions s` с группой `g`; `$1` — занятие, `$2` —
/// организация, `$3` — филиал.
const SESSION_IN_BRANCH: &str = "s.id = $1 AND s.org_id = $2 AND g.branch_id = $3";

/// Состав занятия `s` (CTE `s` с колонками `id`, `group_id`, `date`, `status`): строки журнала `a` (`id`, `kind`,
/// `presence`; `$1` — занятие) и, у запланированного, записанные в группу на дату занятия без строки журнала (`SessionRoster`).
const ROSTER: &str = "
    SELECT a.id, a.client_id, a.kind::text AS kind, a.presence::text AS presence
      FROM session_attendance a
      JOIN s ON s.id = a.session_id
    UNION ALL
    SELECT NULL::uuid, e.client_id, 'regular', NULL
      FROM (SELECT DISTINCT en.client_id
              FROM enrollments en
              JOIN s ON en.group_id = s.group_id
             WHERE s.status = 'scheduled'
               AND en.enrolled_at::date <= s.date
               AND (en.left_at IS NULL OR en.left_at::date >= s.date)) e
     WHERE NOT EXISTS (SELECT 1 FROM session_attendance a
                        WHERE a.session_id = $1 AND a.client_id = e.client_id)";

/// Строка журнала занятия.
#[derive(sqlx::FromRow)]
struct JournalRow {
    /// Группа.
    group_id: GroupId,
    /// Название группы.
    group_name: String,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Статус.
    status: SessionStatus,
    /// Зал.
    hall_id: HallId,
    /// Название зала.
    hall_name: String,
    /// Начало наступило в поясе организации.
    has_started: bool,
    /// Тренеры.
    coaches: Json<Vec<ScheduleCoachSchema>>,
    /// Состав с отметками по имени.
    participants: Json<Vec<JournalParticipantSchema>>,
}

/// Журнал занятия [session_id] текущего филиала организации [ctx] в момент [now] (`DbSessionJournalView`):
/// состав с отметками и метками по имени, тренеры, признак «началось»; `SESSION_NOT_FOUND`, если занятия нет.
pub async fn session_journal(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    session_id: SessionId,
    now: Timestamp,
) -> Result<SessionJournalResponse, AppError> {
    let sql = format!(
        "WITH s AS (
             SELECT s.id, s.org_id, s.group_id, g.name AS group_name, s.date, s.start_time, s.end_time,
                    s.status, h.id AS hall_id, h.name AS hall_name,
                    (s.date + s.start_time) AT TIME ZONE o.timezone <= $4 AS has_started
               FROM sessions s
               JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
               JOIN halls h ON h.id = s.hall_id
               JOIN organizations o ON o.id = s.org_id
              WHERE {SESSION_IN_BRANCH}
         ),
         roster AS ({ROSTER})
         SELECT s.group_id, s.group_name, s.date, s.start_time, s.end_time, s.status, s.hall_id, s.hall_name,
                s.has_started, {COACHES_JSON} AS coaches,
                (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                            'clientId', c.id, 'name', c.name, 'kind', upper(r.kind),
                            'presence', upper(r.presence), 'labels', {labels},
                            'absenceNotice', (SELECT jsonb_build_object('phone', ca.phone_digits, 'createdAt', n.created_at)
                                                FROM client_app_absence_notices n
                                                JOIN client_app_access ca ON ca.id = n.access_id
                                               WHERE n.session_id = s.id AND n.client_id = r.client_id
                                                 AND n.cancelled_at IS NULL)
                        ) ORDER BY c.name, c.id), '[]'::jsonb)
                   FROM roster r
                   JOIN clients c ON c.id = r.client_id AND c.org_id = s.org_id) AS participants
           FROM s",
        labels = labels_json("r"),
    );
    let row: Option<JournalRow> = sqlx::query_as(&sql)
        .bind(session_id)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(now.to_sqlx())
        .fetch_optional(conn)
        .await?;
    let row = athletica_core::ensure_some!(row, "SESSION_NOT_FOUND", "Занятие не найдено");
    Ok(SessionJournalResponse {
        session_id,
        group: ScheduleGroupSchema {
            id: row.group_id,
            name: row.group_name,
        },
        date: LocalDate(row.date.to_jiff()),
        start_time: LocalTime(row.start_time.to_jiff()),
        end_time: LocalTime(row.end_time.to_jiff()),
        hall: ScheduleHallSchema {
            id: row.hall_id,
            name: row.hall_name,
        },
        coaches: row.coaches.0,
        status: row.status,
        has_started: row.has_started,
        participants: row.participants.0,
    })
}

/// Строка предпросмотра списаний: участник, действующее списание и кандидат подбора.
#[derive(sqlx::FromRow)]
struct DebitRow {
    /// Участник.
    client_id: ClientId,
    /// Присутствие (`present`/`absent`).
    presence: Option<String>,
    /// Статус занятия.
    status: SessionStatus,
    /// Абонемент действующего списания.
    debited_id: Option<MembershipId>,
    /// Его название.
    debited_name: Option<String>,
    /// Его остаток занятий.
    debited_remaining: Option<i32>,
    /// Его всего занятий.
    debited_total: Option<i32>,
    /// Кандидат подбора.
    candidate_id: Option<MembershipId>,
    /// Его название.
    candidate_name: Option<String>,
    /// Его состояние (`ACTIVE`/`INACTIVE`).
    candidate_state: Option<String>,
    /// Его остаток занятий.
    candidate_remaining: Option<i32>,
    /// Его всего занятий.
    candidate_total: Option<i32>,
    /// Конец заморозки, в период которой попадает занятие.
    candidate_freeze_end: Option<jiff_sqlx::Date>,
    /// Причина заморозки.
    candidate_freeze_reason: Option<String>,
}

/// Дата окончания абонемента «с даты» `m`, если он активируется датой `m.activate_on`
/// (`MembershipCandidateSql.ON_DATE_END`).
const ON_DATE_END: &str = "
    (CASE
         WHEN m.duration_unit = 'DAYS' THEN m.activate_on + (m.duration_value - 1)
         WHEN EXTRACT(DAY FROM m.activate_on + make_interval(months => m.duration_value))
              < EXTRACT(DAY FROM m.activate_on)
             THEN (m.activate_on + make_interval(months => m.duration_value))::date
         ELSE (m.activate_on + make_interval(months => m.duration_value))::date - 1
     END)";

/// Предпросмотр списаний за занятие [session_id] текущего филиала организации [ctx] в момент [now]
/// (`DbSessionDebitPreviewView`): у проведённого — фактическое списание, у запланированного — кандидат подбора
/// с активацией и заморозкой; `SESSION_NOT_FOUND`, если занятия нет.
///
/// Правило подбора — копия `MembershipCandidateSql` (условие и порядок), по которому списывает Kotlin
/// (`DbMemberships.debitCandidate`, раздел 5): пока раздел 5 не переведён, правило меняется в обоих местах.
pub async fn debit_preview(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    session_id: SessionId,
    now: Timestamp,
) -> Result<SessionDebitPreviewResponse, AppError> {
    let found: Option<SessionId> = sqlx::query_scalar(&format!(
        "SELECT s.id FROM sessions s JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
          WHERE {SESSION_IN_BRANCH}"
    ))
    .bind(session_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    athletica_core::ensure_some!(found, "SESSION_NOT_FOUND", SESSION_NOT_FOUND.get(ctx.lang));
    let sql = format!(
        "WITH s AS (
             SELECT s.id, s.org_id, s.group_id, s.date, s.status,
                    ($4::timestamptz AT TIME ZONE o.timezone)::date AS today
               FROM sessions s
               JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
               JOIN organizations o ON o.id = s.org_id
              WHERE {SESSION_IN_BRANCH}
         ),
         roster AS ({ROSTER})
         SELECT r.client_id, r.presence, s.status,
                dm.id AS debited_id, dm.name AS debited_name,
                dm.sessions_remaining AS debited_remaining, dm.sessions_total AS debited_total,
                c.id AS candidate_id, c.name AS candidate_name, c.state AS candidate_state,
                c.sessions_remaining AS candidate_remaining, c.sessions_total AS candidate_total,
                c.freeze_end AS candidate_freeze_end, c.freeze_reason AS candidate_freeze_reason
           FROM roster r
          CROSS JOIN s
           LEFT JOIN membership_debits d
                  ON d.session_id = s.id AND d.client_id = r.client_id AND d.reversed_at IS NULL
           LEFT JOIN memberships dm ON dm.id = d.membership_id
           LEFT JOIN LATERAL (
               SELECT m.id, m.name, m.state, m.sessions_remaining, m.sessions_total,
                      CASE WHEN m.freeze_end >= s.today AND s.date BETWEEN m.freeze_start AND m.freeze_end
                           THEN m.freeze_end END AS freeze_end,
                      m.freeze_reason
                 FROM memberships m
                WHERE s.status = 'scheduled'
                  AND m.org_id = $2
                  AND m.client_id = r.client_id
                  AND EXISTS (SELECT 1 FROM membership_groups mg
                               WHERE mg.membership_id = m.id AND mg.group_id = s.group_id)
                  AND (m.sessions_remaining IS NULL OR m.sessions_remaining > 0)
                  AND (
                      (m.state = 'ACTIVE' AND s.date BETWEEN m.start_date AND m.end_date)
                      OR (m.state = 'INACTIVE' AND m.activation_mode = 'ON_DATE'
                          AND m.activate_on <= s.today
                          AND s.date BETWEEN m.activate_on AND {ON_DATE_END})
                      OR (m.state = 'INACTIVE' AND m.activation_mode = 'ON_FIRST_VISIT'
                          AND s.date >= m.issued_on
                          AND (m.activation_deadline IS NULL OR s.date <= m.activation_deadline))
                  )
                ORDER BY CASE WHEN m.state = 'ACTIVE' THEN 1 WHEN m.activation_mode = 'ON_DATE' THEN 2 ELSE 3 END,
                         CASE WHEN m.freeze_end >= s.today AND s.date BETWEEN m.freeze_start AND m.freeze_end
                              THEN 1 ELSE 0 END,
                         CASE WHEN m.state = 'ACTIVE' THEN m.end_date
                              WHEN m.activation_mode = 'ON_DATE' THEN {ON_DATE_END} END NULLS LAST,
                         m.created_at,
                         m.id
                LIMIT 1
           ) c ON TRUE
          ORDER BY r.client_id"
    );
    let rows: Vec<DebitRow> = sqlx::query_as(&sql)
        .bind(session_id)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(now.to_sqlx())
        .fetch_all(conn)
        .await?;
    let participants = rows
        .into_iter()
        .map(|row| ParticipantDebitSchema {
            client_id: row.client_id,
            debit: debit_state(row),
        })
        .collect();
    Ok(SessionDebitPreviewResponse { participants })
}

/// Состояние списания участника: фактическое для проведённого занятия, кандидат — для запланированного.
fn debit_state(row: DebitRow) -> ParticipantDebitStateSchema {
    if let (Some(id), Some(name)) = (row.debited_id, row.debited_name) {
        return ParticipantDebitStateSchema::Debited(ParticipantDebitStateSchemaDebited {
            membership: DebitMembershipSchema {
                id,
                name,
                sessions_remaining: row.debited_remaining,
                sessions_total: row.debited_total,
            },
        });
    }
    if row.status == SessionStatus::Completed {
        return if row.presence.as_deref() == Some("present") {
            ParticipantDebitStateSchema::NoMembership(ParticipantDebitStateSchemaNoMembership {})
        } else {
            ParticipantDebitStateSchema::NotDebited(ParticipantDebitStateSchemaNotDebited {})
        };
    }
    match (row.candidate_id, row.candidate_name) {
        (Some(id), Some(name)) => {
            ParticipantDebitStateSchema::WillDebit(ParticipantDebitStateSchemaWillDebit {
                membership: DebitMembershipSchema {
                    id,
                    name,
                    sessions_remaining: row.candidate_remaining,
                    sessions_total: row.candidate_total,
                },
                activates: row.candidate_state.as_deref() == Some("INACTIVE"),
                freeze: row.candidate_freeze_end.map(|end| DebitFreezeSchema {
                    end_date: LocalDate(end.to_jiff()),
                    reason: row.candidate_freeze_reason.unwrap_or_default(),
                }),
            })
        }
        _ => ParticipantDebitStateSchema::NoMembership(ParticipantDebitStateSchemaNoMembership {}),
    }
}

/// Строка истории посещений клиента.
#[derive(sqlx::FromRow)]
struct ClientAttendanceRow {
    /// Занятие.
    id: SessionId,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Группа.
    group_id: GroupId,
    /// Название группы.
    group_name: String,
    /// Присутствие.
    presence: AttendancePresence,
    /// Метки.
    labels: Json<Vec<api::generated::models::AttendanceLabelSchema>>,
}

/// Отметки клиента [client_id] организации [ctx] в проведённых занятиях всех филиалов за [from]..[to]
/// включительно по времени занятия (`DbClientAttendanceView`); чужой клиент — пустой список, как в Kotlin.
pub async fn client_attendance(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
    from: Date,
    to: Date,
) -> Result<ClientAttendanceResponse, AppError> {
    let sql = format!(
        "SELECT s.id, s.date, s.start_time, g.id AS group_id, g.name AS group_name, a.presence,
                {labels} AS labels
           FROM session_attendance a
           JOIN sessions s ON s.id = a.session_id
           JOIN groups g ON g.id = s.group_id
          WHERE s.org_id = $1 AND a.client_id = $2 AND s.status = 'completed'
            AND s.date BETWEEN $3 AND $4 AND a.presence IS NOT NULL
          ORDER BY s.date, s.start_time, s.id",
        labels = labels_json("a"),
    );
    let rows: Vec<ClientAttendanceRow> = sqlx::query_as(&sql)
        .bind(ctx.org_id)
        .bind(client_id)
        .bind(from.to_sqlx())
        .bind(to.to_sqlx())
        .fetch_all(conn)
        .await?;
    let items = rows
        .into_iter()
        .map(|row| ClientAttendanceItemSchema {
            session_id: row.id,
            group: ScheduleGroupSchema {
                id: row.group_id,
                name: row.group_name,
            },
            date: LocalDate(row.date.to_jiff()),
            start_time: LocalTime(row.start_time.to_jiff()),
            presence: row.presence,
            labels: row.labels.0,
        })
        .collect();
    Ok(ClientAttendanceResponse { items })
}

/// Сводка группы: занятия и строки участников.
#[derive(sqlx::FromRow)]
struct GroupAttendanceRow {
    /// Проведённые занятия периода.
    sessions: Json<Vec<AttendanceSessionSchema>>,
    /// Участники с отметками по имени.
    participants: Json<Vec<GroupAttendanceRowSchema>>,
}

/// Сводка посещаемости группы [group_id] текущего филиала организации [ctx] по проведённым занятиям за
/// [from]..[to] включительно (`DbGroupAttendanceView`); группа другого филиала или чужая — пустая сводка.
pub async fn group_attendance(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    group_id: GroupId,
    from: Date,
    to: Date,
) -> Result<GroupAttendanceResponse, AppError> {
    let sql = format!(
        "WITH ss AS (
             SELECT s.id, s.date, s.start_time
               FROM sessions s
               JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
              WHERE s.org_id = $1 AND s.group_id = $2 AND g.branch_id = $3 AND s.status = 'completed'
                AND s.date BETWEEN $4 AND $5
         ),
         marks AS (
             SELECT a.client_id, c.name,
                    COUNT(*) FILTER (WHERE a.presence = 'present') AS present_count,
                    COUNT(*) FILTER (WHERE a.presence = 'absent') AS absent_count,
                    jsonb_agg(jsonb_build_object(
                        'sessionId', a.session_id, 'presence', upper(a.presence::text),
                        'labels', {labels}
                    ) ORDER BY ss.date, ss.start_time, ss.id) AS marks
               FROM session_attendance a
               JOIN ss ON ss.id = a.session_id
               JOIN clients c ON c.id = a.client_id AND c.org_id = $1
              WHERE a.presence IS NOT NULL
              GROUP BY a.client_id, c.name
         )
         SELECT (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', id, 'date', date, 'startTime', start_time)
                                           ORDER BY date, start_time, id), '[]'::jsonb)
                   FROM ss) AS sessions,
                (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                            'clientId', client_id, 'name', name, 'presentCount', present_count,
                            'absentCount', absent_count, 'marks', marks
                        ) ORDER BY name, client_id), '[]'::jsonb)
                   FROM marks) AS participants",
        labels = labels_json("a"),
    );
    let row: GroupAttendanceRow = sqlx::query_as(&sql)
        .bind(ctx.org_id)
        .bind(group_id)
        .bind(ctx.branch_id)
        .bind(from.to_sqlx())
        .bind(to.to_sqlx())
        .fetch_one(conn)
        .await?;
    Ok(GroupAttendanceResponse {
        sessions: row.sessions.0,
        participants: row.participants.0,
    })
}

#[cfg(test)]
mod tests {
    use athletica_core::ids::{AttendanceLabelId, BranchId};
    use jiff::civil::{date, time};
    use serde_json::{Value, json};

    use super::*;
    use crate::testing::SessionFixture;

    /// День занятий тестов: 10:00 по Москве — 07:00 UTC.
    fn day() -> Date {
        date(2026, 12, 7)
    }

    fn before_start() -> Timestamp {
        "2026-12-07T06:00:00Z".parse().unwrap()
    }

    fn after_start() -> Timestamp {
        "2026-12-07T08:00:00Z".parse().unwrap()
    }

    async fn client(fixture: &SessionFixture, name: &str) -> ClientId {
        let id = ClientId::generate();
        sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')")
            .bind(id)
            .bind(fixture.ctx.org_id)
            .bind(name)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        id
    }

    /// Клиент [name], записанный в группу [group] задолго до дня занятий.
    async fn member(fixture: &SessionFixture, group: GroupId, name: &str) -> ClientId {
        let id = client(fixture, name).await;
        sqlx::query(
            "INSERT INTO enrollments (client_id, group_id, enrolled_at) VALUES ($1, $2, '2026-01-01T12:00:00Z')",
        )
        .bind(id)
        .bind(group)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        id
    }

    async fn label(fixture: &SessionFixture, name: &str, position: i32) -> AttendanceLabelId {
        let id = AttendanceLabelId::generate();
        sqlx::query(
            "INSERT INTO attendance_labels (id, org_id, name, scope, position) VALUES ($1, $2, $3, 'any', $4)",
        )
        .bind(id)
        .bind(fixture.ctx.org_id)
        .bind(name)
        .bind(position)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        id
    }

    /// Строка журнала занятия [session] клиента [client] видом [kind] с присутствием [presence] и метками [labels].
    async fn row(
        fixture: &SessionFixture,
        session: SessionId,
        client: ClientId,
        kind: &str,
        presence: Option<&str>,
        labels: &[AttendanceLabelId],
    ) {
        let labels: Vec<uuid::Uuid> = labels.iter().map(|it| it.0).collect();
        sqlx::query(
            "WITH a AS (
                 INSERT INTO session_attendance (session_id, client_id, kind, presence)
                 VALUES ($1, $2, $3::attendance_kind, $4::attendance_presence) RETURNING id)
             INSERT INTO session_attendance_labels (attendance_id, label_id)
             SELECT a.id, l FROM a, unnest($5::uuid[]) AS l",
        )
        .bind(session)
        .bind(client)
        .bind(kind)
        .bind(presence)
        .bind(&labels)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
    }

    fn label_json(id: AttendanceLabelId, name: &str, position: i32) -> Value {
        json!({"id": id, "name": name, "scope": "ANY", "position": position, "isArchived": false})
    }

    #[tokio::test]
    async fn journal_of_scheduled_session_lists_roster_by_name() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let session = fixture.session(group, day(), time(10, 0, 0, 0)).await;
        let coach = fixture.employee("Тренер").await;
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(session)
            .bind(coach)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        let boris = member(&fixture, group, "Борис").await;
        let anna = member(&fixture, group, "Анна").await;
        let vera = client(&fixture, "Вера").await;
        let sick = label(&fixture, "Болеет", 2).await;
        let warned = label(&fixture, "Предупредил", 1).await;
        row(
            &fixture,
            session,
            anna,
            "regular",
            Some("absent"),
            &[sick, warned],
        )
        .await;
        row(&fixture, session, vera, "one_time", Some("present"), &[]).await;
        sqlx::query(
            "WITH ca AS (
                 INSERT INTO client_app_access (id, org_id, client_id, phone_digits, status, invited_at, status_changed_at)
                 VALUES (uuidv7(), $1, $2, '79990001122', 'CONNECTED', '2026-12-01Z', '2026-12-01Z') RETURNING id)
             INSERT INTO client_app_absence_notices (session_id, client_id, access_id, created_at)
             SELECT $3, $2, ca.id, '2026-12-06T18:00:00Z' FROM ca",
        )
        .bind(fixture.ctx.org_id)
        .bind(boris)
        .bind(session)
        .execute(&fixture.db.pool)
        .await
        .unwrap();

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let journal = session_journal(&fixture.ctx, &mut conn, session, before_start())
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&journal).unwrap(),
            json!({
                "sessionId": session, "group": {"id": group, "name": "Утро"}, "date": "2026-12-07",
                "startTime": "10:00", "endTime": "11:00", "hall": {"id": fixture.hall, "name": "Большой"},
                "coaches": [{"id": coach, "name": "Тренер"}], "status": "SCHEDULED", "hasStarted": false,
                "participants": [
                    {"clientId": anna, "name": "Анна", "kind": "REGULAR", "presence": "ABSENT",
                     "labels": [label_json(warned, "Предупредил", 1), label_json(sick, "Болеет", 2)],
                     "absenceNotice": null},
                    {"clientId": boris, "name": "Борис", "kind": "REGULAR", "presence": null, "labels": [],
                     "absenceNotice": {"phone": "79990001122", "createdAt": "2026-12-06T18:00:00Z"}},
                    {"clientId": vera, "name": "Вера", "kind": "ONE_TIME", "presence": "PRESENT", "labels": [],
                     "absenceNotice": null},
                ],
            })
        );
    }

    #[tokio::test]
    async fn journal_of_completed_session_reads_only_journal_rows() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let session = fixture.session(group, day(), time(10, 0, 0, 0)).await;
        let came = member(&fixture, group, "Пришёл").await;
        member(&fixture, group, "Записан задним числом").await;
        row(&fixture, session, came, "regular", Some("present"), &[]).await;
        fixture.set_status(session, "completed").await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let journal = session_journal(&fixture.ctx, &mut conn, session, after_start())
            .await
            .unwrap();
        assert!(journal.has_started);
        assert_eq!(journal.status, SessionStatus::Completed);
        let ids: Vec<ClientId> = journal.participants.iter().map(|it| it.client_id).collect();
        assert_eq!(ids, [came]);
    }

    #[tokio::test]
    async fn session_of_other_branch_has_no_journal_or_debit_preview() {
        let fixture = SessionFixture::new().await;
        let other: BranchId = fixture.branch("Север").await;
        let group = fixture.group("Север", other).await;
        let session = fixture.session(group, day(), time(10, 0, 0, 0)).await;
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let error = session_journal(&fixture.ctx, &mut conn, session, after_start())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_NOT_FOUND");
        let error = debit_preview(&fixture.ctx, &mut conn, session, after_start())
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "SESSION_NOT_FOUND: Занятие не найдено");
    }

    #[tokio::test]
    async fn client_attendance_lists_completed_marks_of_all_branches_in_period() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let other = fixture.group("Север", fixture.branch("Север").await).await;
        let anna = client(&fixture, "Анна").await;
        let late = label(&fixture, "Опоздал", 1).await;
        let early = fixture.session(group, day(), time(9, 0, 0, 0)).await;
        let elsewhere = fixture.session(other, day(), time(12, 0, 0, 0)).await;
        let cancelled = fixture.session(group, day(), time(15, 0, 0, 0)).await;
        let outside = fixture
            .session(group, date(2026, 12, 8), time(10, 0, 0, 0))
            .await;
        row(&fixture, early, anna, "regular", Some("present"), &[late]).await;
        row(&fixture, elsewhere, anna, "one_time", Some("absent"), &[]).await;
        row(&fixture, cancelled, anna, "regular", Some("present"), &[]).await;
        row(&fixture, outside, anna, "regular", Some("present"), &[]).await;
        for session in [early, elsewhere, outside] {
            fixture.set_status(session, "completed").await;
        }
        fixture.set_status(cancelled, "cancelled").await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let attendance = client_attendance(&fixture.ctx, &mut conn, anna, day(), day())
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&attendance).unwrap(),
            json!({"items": [
                {"sessionId": early, "group": {"id": group, "name": "Утро"}, "date": "2026-12-07",
                 "startTime": "09:00", "presence": "PRESENT", "labels": [label_json(late, "Опоздал", 1)]},
                {"sessionId": elsewhere, "group": {"id": other, "name": "Север"}, "date": "2026-12-07",
                 "startTime": "12:00", "presence": "ABSENT", "labels": []},
            ]})
        );
    }

    #[tokio::test]
    async fn group_attendance_summarizes_completed_sessions_of_current_branch() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let anna = client(&fixture, "Анна").await;
        let boris = client(&fixture, "Борис").await;
        let first = fixture.session(group, day(), time(9, 0, 0, 0)).await;
        let second = fixture
            .session(group, date(2026, 12, 8), time(9, 0, 0, 0))
            .await;
        let planned = fixture
            .session(group, date(2026, 12, 9), time(9, 0, 0, 0))
            .await;
        row(&fixture, first, anna, "regular", Some("present"), &[]).await;
        row(&fixture, second, anna, "regular", Some("absent"), &[]).await;
        row(&fixture, first, boris, "regular", Some("present"), &[]).await;
        row(&fixture, planned, boris, "regular", Some("present"), &[]).await;
        fixture.set_status(first, "completed").await;
        fixture.set_status(second, "completed").await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let summary = group_attendance(&fixture.ctx, &mut conn, group, day(), date(2026, 12, 31))
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&summary).unwrap(),
            json!({
                "sessions": [
                    {"id": first, "date": "2026-12-07", "startTime": "09:00"},
                    {"id": second, "date": "2026-12-08", "startTime": "09:00"},
                ],
                "participants": [
                    {"clientId": anna, "name": "Анна", "presentCount": 1, "absentCount": 1, "marks": [
                        {"sessionId": first, "presence": "PRESENT", "labels": []},
                        {"sessionId": second, "presence": "ABSENT", "labels": []},
                    ]},
                    {"clientId": boris, "name": "Борис", "presentCount": 1, "absentCount": 0, "marks": [
                        {"sessionId": first, "presence": "PRESENT", "labels": []},
                    ]},
                ],
            })
        );

        let other = fixture.group("Север", fixture.branch("Север").await).await;
        let elsewhere = fixture.session(other, day(), time(9, 0, 0, 0)).await;
        row(&fixture, elsewhere, anna, "regular", Some("present"), &[]).await;
        fixture.set_status(elsewhere, "completed").await;
        let summary = group_attendance(&fixture.ctx, &mut conn, other, day(), day())
            .await
            .unwrap();
        assert!(summary.sessions.is_empty() && summary.participants.is_empty());
    }

    /// Абонемент клиента [client] на группу [group]: [state] со сроком [term], активацией [activation] и
    /// заморозкой [freeze] (начало, конец).
    async fn membership(
        fixture: &SessionFixture,
        client: ClientId,
        group: GroupId,
        state: &str,
        term: Option<(Date, Date)>,
        activation: &str,
        freeze: Option<(Date, Date)>,
    ) -> MembershipId {
        let id: MembershipId = sqlx::query_scalar(
            "WITH s AS (
                 INSERT INTO sales (org_id, client_id, sold_on) VALUES ($1, $2, DATE '2026-11-01') RETURNING id),
             i AS (
                 INSERT INTO sale_items (sale_id, kind, name, quantity, unit_price, amount)
                 SELECT id, 'membership', 'Абонемент', 1, 0, 0 FROM s RETURNING id)
             INSERT INTO memberships (org_id, client_id, name, state, activation_mode, duration_value, duration_unit,
                                      close_mode, issued_on, sale_item_id, start_date, end_date, sessions_total,
                                      sessions_remaining, freeze_start, freeze_end, freeze_reason)
             SELECT $1, $2, 'Абонемент', $3, $4, 1, 'MONTH', 'MANUAL', DATE '2026-11-01', i.id, $5, $6, 8, 5,
                    $7, $8, CASE WHEN $7 IS NOT NULL THEN 'Отпуск' END
             FROM i RETURNING id",
        )
        .bind(fixture.ctx.org_id)
        .bind(client)
        .bind(state)
        .bind(activation)
        .bind(term.map(|it| it.0.to_sqlx()))
        .bind(term.map(|it| it.1.to_sqlx()))
        .bind(freeze.map(|it| it.0.to_sqlx()))
        .bind(freeze.map(|it| it.1.to_sqlx()))
        .fetch_one(&fixture.db.pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO membership_groups (membership_id, group_id) VALUES ($1, $2)")
            .bind(id)
            .bind(group)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        id
    }

    #[tokio::test]
    async fn debit_preview_shows_debit_of_completed_and_candidate_of_scheduled_session() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let term = Some((date(2026, 12, 1), date(2026, 12, 31)));

        let completed = fixture.session(group, day(), time(9, 0, 0, 0)).await;
        let debited = client(&fixture, "Списано").await;
        let absent = client(&fixture, "Не пришёл").await;
        let unpaid = client(&fixture, "Без абонемента").await;
        let paid = membership(&fixture, debited, group, "ACTIVE", term, "IMMEDIATE", None).await;
        row(
            &fixture,
            completed,
            debited,
            "regular",
            Some("present"),
            &[],
        )
        .await;
        row(&fixture, completed, absent, "regular", Some("absent"), &[]).await;
        row(&fixture, completed, unpaid, "regular", Some("present"), &[]).await;
        sqlx::query(
            "INSERT INTO membership_debits (org_id, membership_id, client_id, session_id, kind)
             VALUES ($1, $2, $3, $4, 'REGULAR')",
        )
        .bind(fixture.ctx.org_id)
        .bind(paid)
        .bind(debited)
        .bind(completed)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        fixture.set_status(completed, "completed").await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let preview = debit_preview(&fixture.ctx, &mut conn, completed, after_start())
            .await
            .unwrap();
        let state = |client: ClientId, preview: &SessionDebitPreviewResponse| {
            let found = preview
                .participants
                .iter()
                .find(|it| it.client_id == client);
            serde_json::to_value(&found.unwrap().debit).unwrap()
        };
        assert_eq!(
            state(debited, &preview),
            json!({"type": "debited", "membership": {"id": paid, "name": "Абонемент", "sessionsRemaining": 5, "sessionsTotal": 8}})
        );
        assert_eq!(state(absent, &preview), json!({"type": "not_debited"}));
        assert_eq!(state(unpaid, &preview), json!({"type": "no_membership"}));

        let scheduled = fixture
            .session(group, date(2026, 12, 10), time(9, 0, 0, 0))
            .await;
        let frozen = member(&fixture, group, "Заморожен").await;
        let first_visit = member(&fixture, group, "Первое посещение").await;
        let nothing = member(&fixture, group, "Ничего").await;
        let ice = membership(
            &fixture,
            frozen,
            group,
            "ACTIVE",
            term,
            "IMMEDIATE",
            Some((date(2026, 12, 9), date(2026, 12, 12))),
        )
        .await;
        let fresh = membership(
            &fixture,
            first_visit,
            group,
            "INACTIVE",
            None,
            "ON_FIRST_VISIT",
            None,
        )
        .await;
        let preview = debit_preview(&fixture.ctx, &mut conn, scheduled, after_start())
            .await
            .unwrap();
        assert_eq!(
            state(frozen, &preview),
            json!({"type": "will_debit", "membership": {"id": ice, "name": "Абонемент", "sessionsRemaining": 5, "sessionsTotal": 8},
                   "activates": false, "freeze": {"endDate": "2026-12-12", "reason": "Отпуск"}})
        );
        assert_eq!(
            state(first_visit, &preview),
            json!({"type": "will_debit", "membership": {"id": fresh, "name": "Абонемент", "sessionsRemaining": 5, "sessionsTotal": 8},
                   "activates": true, "freeze": null})
        );
        assert_eq!(state(nothing, &preview), json!({"type": "no_membership"}));
    }
}
