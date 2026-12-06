//! Проекции раздела «Группы» — аналоги `read/groups` (`DbGroupListView`, `DbGroupDetailView`,
//! `DbGroupRosterView`, `DbGroupSessionsView`).
//!
//! Скоуп — организация и текущий филиал запроса: группа другого филиала не найдена. Расписание, тренеры,
//! дисциплины и занятия приходят JSONB-агрегатами того же запроса. «Сегодня» и «сейчас» — параметры
//! ([`Date`], [`Timestamp`] из `Clock`), а не часы базы.

use api::generated::models::{
    GroupClientAttention, GroupDetailResponse, GroupDiscipline, GroupEmployee, GroupListItem,
    GroupListResponse, GroupRosterClient, GroupRosterMembership, GroupRosterResponse,
    GroupSelectItem, GroupSessionSchema, GroupSessionsResponse, ScheduleSlot,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, DisciplineId, EmployeeId, GroupId, MembershipId, UploadId};
use athletica_core::money::Money;
use athletica_core::subscription::ActiveStatus;
use athletica_core::time::LocalDate;
use i18n::clients::GROUP_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Расписание группы `g`, действующее на дату `$today`, с названиями залов и периодами, по дню и времени
/// начала (`DbGroupListView.SCHEDULE_JSON`); без фильтра по дате проекция показала бы все версии слота.
fn schedule_json(today: &str) -> String {
    format!(
        "(SELECT COALESCE(jsonb_agg(jsonb_build_object(
                    'dayOfWeek', ss.day_of_week,
                    'startAt', ss.start_time,
                    'endAt', ss.end_time,
                    'hallId', ss.hall_id,
                    'hallName', h.name,
                    'validity', jsonb_build_object('from', lower(ss.validity), 'to', upper(ss.validity))
                ) ORDER BY ss.day_of_week, ss.start_time), '[]'::jsonb)
           FROM schedule_slots ss
           LEFT JOIN halls h ON h.id = ss.hall_id
          WHERE ss.group_id = g.id AND ss.validity @> {today}::date)"
    )
}

/// Ближайшее после `$today` изменение расписания группы `g`: начало не вступившей версии или окончание
/// действующей (`SCHEDULE_CHANGE_AT`).
fn schedule_change_at(today: &str) -> String {
    format!(
        "(SELECT MIN(d) FROM (
                    SELECT lower(ss.validity) AS d FROM schedule_slots ss WHERE ss.group_id = g.id
                    UNION ALL
                    SELECT upper(ss.validity) FROM schedule_slots ss WHERE ss.group_id = g.id
                ) changes
          WHERE d > {today}::date)"
    )
}

/// Тренеры группы `g` по имени (`EMPLOYEES_JSON`).
const EMPLOYEES_JSON: &str = "
    (SELECT COALESCE(jsonb_agg(jsonb_build_object(
                'id', e.id, 'name', e.name, 'avatarId', e.avatar_id
            ) ORDER BY e.name), '[]'::jsonb)
       FROM group_employees ge
       JOIN employees e ON e.id = ge.employee_id
      WHERE ge.group_id = g.id)";

/// Параметры списка групп: пустой список — без фильтра.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupListQuery {
    /// Подстрока названия без учёта регистра; `None` или пробелы — без поиска.
    pub name: Option<String>,
    /// Группы хотя бы с одной из дисциплин.
    pub discipline_ids: Vec<DisciplineId>,
    /// Группы хотя бы с одним из тренеров.
    pub employee_ids: Vec<EmployeeId>,
}

/// Строка списка групп.
#[derive(sqlx::FromRow)]
struct GroupListRow {
    /// Идентификатор.
    id: GroupId,
    /// Название.
    name: String,
    /// Действующее расписание.
    schedule: Json<Vec<ScheduleSlot>>,
    /// Тренеры.
    employees: Json<Vec<GroupEmployee>>,
    /// Ближайшее изменение расписания.
    schedule_change_at: Option<jiff_sqlx::Date>,
}

/// Группы текущего филиала организации [ctx], подходящие под [query], по названию; расписание — действующее
/// на [today]. `total` — все группы филиала без фильтров: список не постраничный.
pub async fn group_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &GroupListQuery,
    today: Date,
) -> Result<GroupListResponse, AppError> {
    let pattern = query
        .name
        .as_deref()
        .map(str::trim)
        .filter(|it| !it.is_empty())
        .map(|it| format!("%{it}%"));
    let discipline_ids: Vec<Uuid> = query.discipline_ids.iter().map(|it| it.0).collect();
    let employee_ids: Vec<Uuid> = query.employee_ids.iter().map(|it| it.0).collect();
    let sql = format!(
        "SELECT g.id, g.name, {schedule} AS schedule, {EMPLOYEES_JSON} AS employees,
                {change} AS schedule_change_at
           FROM groups g
          WHERE g.org_id = $1 AND g.branch_id = $2
            AND ($4::text IS NULL OR g.name ILIKE $4)
            AND (cardinality($5::uuid[]) = 0 OR EXISTS (SELECT 1 FROM group_disciplines gd
                  WHERE gd.group_id = g.id AND gd.discipline_id = ANY($5)))
            AND (cardinality($6::uuid[]) = 0 OR EXISTS (SELECT 1 FROM group_employees ge
                  WHERE ge.group_id = g.id AND ge.employee_id = ANY($6)))
          ORDER BY g.name",
        schedule = schedule_json("$3"),
        change = schedule_change_at("$3"),
    );
    let rows: Vec<GroupListRow> = sqlx::query_as(&sql)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(today.to_sqlx())
        .bind(pattern)
        .bind(&discipline_ids)
        .bind(&employee_ids)
        .fetch_all(&mut *conn)
        .await?;
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM groups g WHERE g.org_id = $1 AND g.branch_id = $2",
    )
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_one(conn)
    .await?;
    Ok(GroupListResponse {
        groups: rows
            .into_iter()
            .map(|row| GroupListItem {
                id: row.id,
                name: row.name,
                schedule: row.schedule.0,
                schedule_change_at: row.schedule_change_at.map(|it| LocalDate(it.to_jiff())),
                employees: row.employees.0,
            })
            .collect(),
        total: i32::try_from(total).map_err(|err| AppError::Internal(err.into()))?,
    })
}

/// Группы текущего филиала организации [ctx] для выпадающих списков, по названию.
pub async fn group_select(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<Vec<GroupSelectItem>, AppError> {
    let rows: Vec<(GroupId, String)> = sqlx::query_as(
        "SELECT g.id, g.name FROM groups g WHERE g.org_id = $1 AND g.branch_id = $2 ORDER BY g.name",
    )
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| GroupSelectItem { id, name })
        .collect())
}

/// Строка карточки группы.
#[derive(sqlx::FromRow)]
struct GroupDetailRow {
    /// Идентификатор.
    id: GroupId,
    /// Название.
    name: String,
    /// Показ в виджетах.
    shown_in_widgets: bool,
    /// Действующее расписание.
    schedule: Json<Vec<ScheduleSlot>>,
    /// Ближайшее изменение расписания.
    schedule_change_at: Option<jiff_sqlx::Date>,
    /// Тренеры.
    employees: Json<Vec<GroupEmployee>>,
    /// Дисциплины по названию.
    disciplines: Json<Vec<GroupDiscipline>>,
}

/// Карточка группы [id] текущего филиала организации [ctx] с расписанием на [today]; `GROUP_NOT_FOUND`, если
/// её нет. Состав группы — [`group_roster`].
pub async fn group_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: GroupId,
    today: Date,
) -> Result<GroupDetailResponse, AppError> {
    let sql = format!(
        "SELECT g.id, g.name, g.shown_in_widgets,
                {schedule} AS schedule,
                {change} AS schedule_change_at,
                {EMPLOYEES_JSON} AS employees,
                (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', d.id, 'name', d.name) ORDER BY d.name), '[]'::jsonb)
                   FROM group_disciplines gd
                   JOIN disciplines d ON d.id = gd.discipline_id
                  WHERE gd.group_id = g.id) AS disciplines
           FROM groups g
          WHERE g.id = $1 AND g.org_id = $2 AND g.branch_id = $4",
        schedule = schedule_json("$3"),
        change = schedule_change_at("$3"),
    );
    let row: Option<GroupDetailRow> = sqlx::query_as(&sql)
        .bind(id)
        .bind(ctx.org_id)
        .bind(today.to_sqlx())
        .bind(ctx.branch_id)
        .fetch_optional(conn)
        .await?;
    let row = athletica_core::ensure_some!(row, "GROUP_NOT_FOUND", GROUP_NOT_FOUND.get(ctx.lang));
    Ok(GroupDetailResponse {
        id: row.id,
        name: row.name,
        schedule: row.schedule.0,
        schedule_change_at: row.schedule_change_at.map(|it| LocalDate(it.to_jiff())),
        disciplines: row.disciplines.0,
        employees: row.employees.0,
        shown_in_widgets: row.shown_in_widgets,
    })
}

/// Строка состава группы: участник с выбранным абонементом группы, неоплаченными занятиями и балансом.
#[derive(sqlx::FromRow)]
struct RosterRow {
    /// Клиент.
    client_id: ClientId,
    /// Имя клиента.
    client_name: String,
    /// Аватар клиента.
    avatar_id: Option<UploadId>,
    /// Абонемент, действующий в группе.
    membership_id: Option<MembershipId>,
    /// Название абонемента.
    membership_name: Option<String>,
    /// Состояние абонемента: `ACTIVE` или `INACTIVE`.
    state: Option<String>,
    /// Всего занятий.
    sessions_total: Option<i32>,
    /// Остаток занятий.
    sessions_remaining: Option<i32>,
    /// Начало срока.
    start_date: Option<jiff_sqlx::Date>,
    /// Окончание срока.
    end_date: Option<jiff_sqlx::Date>,
    /// Есть следующий неактивированный абонемент группы.
    has_next: bool,
    /// Проведённые посещения группы без списания.
    unpaid_sessions: i32,
    /// Баланс клиента.
    balance: Decimal,
}

/// Активные участники группы `$1`. Ступень «к закрытию» — то же определение, что `ActiveStatus.close_pending`
/// (срок вышел или остаток 0): SQL-копия нужна, чтобы выбрать абонемент в `LATERAL`.
const ROSTER_SQL: &str = "
    SELECT
        c.id AS client_id,
        c.name AS client_name,
        c.avatar_id,
        m.id AS membership_id,
        m.name AS membership_name,
        m.state,
        m.sessions_total,
        m.sessions_remaining,
        m.start_date,
        m.end_date,
        EXISTS (SELECT 1
                  FROM memberships n
                  JOIN membership_groups ng ON ng.membership_id = n.id AND ng.group_id = e.group_id
                 WHERE n.client_id = c.id AND n.org_id = c.org_id AND n.state = 'INACTIVE'
                   AND n.id IS DISTINCT FROM m.id) AS has_next,
        (SELECT COUNT(*)::int
           FROM session_attendance a
           JOIN sessions s ON s.id = a.session_id
          WHERE a.client_id = c.id AND a.presence = 'present'
            AND s.group_id = e.group_id AND s.org_id = c.org_id AND s.status = 'completed'
            AND NOT EXISTS (SELECT 1 FROM membership_debits d
                             WHERE d.session_id = s.id AND d.client_id = c.id
                               AND d.reversed_at IS NULL)) AS unpaid_sessions,
        COALESCE((SELECT -SUM(p.amount)
                    FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
                   WHERE a.client_id = c.id AND a.org_id = c.org_id
                     AND a.kind IN ('advance', 'receivable')), 0) AS balance
    FROM enrollments e
    JOIN clients c ON c.id = e.client_id AND c.org_id = $2
    LEFT JOIN LATERAL (
        SELECT mm.*
          FROM memberships mm
          JOIN membership_groups mg ON mg.membership_id = mm.id AND mg.group_id = e.group_id
         WHERE mm.client_id = c.id AND mm.org_id = c.org_id AND mm.state IN ('ACTIVE', 'INACTIVE')
         ORDER BY CASE
                      WHEN mm.state = 'INACTIVE' THEN 1
                      WHEN mm.end_date < $3 OR mm.sessions_remaining <= 0 THEN 2
                      ELSE 0
                  END,
                  mm.end_date NULLS LAST, mm.issued_on, mm.created_at, mm.id
         LIMIT 1
    ) m ON TRUE
    WHERE e.group_id = $1 AND e.left_at IS NULL
    ORDER BY c.name, c.id
";

/// Состав группы [group_id] текущего филиала организации [ctx] на момент [now]: «сегодня» — дата [now]
/// в поясе организации. Признаки «заканчивается» и «к закрытию» выводит [`ActiveStatus`], причину внимания
/// и порядок по ней (затем по имени) — Rust после SQL: состав одной группы невелик и не постраничный.
/// `GROUP_NOT_FOUND`, если группы нет в филиале.
pub async fn group_roster(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    group_id: GroupId,
    now: Timestamp,
) -> Result<GroupRosterResponse, AppError> {
    let today: Option<jiff_sqlx::Date> = sqlx::query_scalar(
        "SELECT ($1 AT TIME ZONE o.timezone)::date
           FROM groups g JOIN organizations o ON o.id = g.org_id
          WHERE g.id = $2 AND g.org_id = $3 AND g.branch_id = $4",
    )
    .bind(now.to_sqlx())
    .bind(group_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(&mut *conn)
    .await?;
    let today =
        athletica_core::ensure_some!(today, "GROUP_NOT_FOUND", GROUP_NOT_FOUND.get(ctx.lang))
            .to_jiff();
    let rows: Vec<RosterRow> = sqlx::query_as(ROSTER_SQL)
        .bind(group_id)
        .bind(ctx.org_id)
        .bind(today.to_sqlx())
        .fetch_all(conn)
        .await?;
    let mut clients = rows
        .into_iter()
        .map(|row| roster_client(ctx, row, today))
        .collect::<Result<Vec<_>, _>>()?;
    clients.sort_by_key(|it| attention_rank(it.attention));
    Ok(GroupRosterResponse { clients })
}

/// Порядок причины внимания: долг, нет абонемента, заканчивается, без причины — последним.
fn attention_rank(attention: Option<GroupClientAttention>) -> u8 {
    match attention {
        Some(GroupClientAttention::Debt) => 0,
        Some(GroupClientAttention::NoMembership) => 1,
        Some(GroupClientAttention::MembershipEnding) => 2,
        None => 3,
    }
}

/// Участник из строки [row] с признаками абонемента на [today].
fn roster_client(
    ctx: &EmployeeCtx,
    row: RosterRow,
    today: Date,
) -> Result<GroupRosterClient, AppError> {
    let status = match (row.state.as_deref(), row.start_date, row.end_date) {
        (Some("ACTIVE"), Some(start), Some(end)) => Some(ActiveStatus::of(
            start.to_jiff(),
            end.to_jiff(),
            row.sessions_remaining,
            today,
        )),
        _ => None,
    };
    let membership = row.membership_id.map(|id| GroupRosterMembership {
        id,
        name: row.membership_name.unwrap_or_default(),
        activated: status.is_some(),
        sessions_total: row.sessions_total,
        sessions_remaining: row.sessions_remaining,
        end_date: row.end_date.map(|it| LocalDate(it.to_jiff())),
        ending_soon: status
            .as_ref()
            .map(|it| it.ending_soon.clone())
            .unwrap_or_default(),
        close_pending: status.as_ref().is_some_and(|it| it.close_pending),
    });
    let balance = Money::from_db(row.balance, ctx.currency)?;
    let unpaid = row.unpaid_sessions;
    let attention = if unpaid > 0 || balance.is_negative() {
        Some(GroupClientAttention::Debt)
    } else {
        match &membership {
            None => Some(GroupClientAttention::NoMembership),
            Some(it) if it.close_pending => Some(GroupClientAttention::NoMembership),
            Some(it) if !it.ending_soon.is_empty() && !row.has_next => {
                Some(GroupClientAttention::MembershipEnding)
            }
            Some(_) => None,
        }
    };
    let exhausted = row.sessions_remaining.is_some_and(|it| it <= 0);
    Ok(GroupRosterClient {
        id: row.client_id,
        name: row.client_name,
        avatar_id: row.avatar_id,
        membership,
        has_next_membership: row.has_next,
        unpaid_sessions: unpaid,
        can_repay: unpaid > 0 && status.is_some() && !exhausted,
        balance,
        attention,
    })
}

/// Занятие `s` с залом `h` в форме [`GroupSessionSchema`] (`DbGroupSessionsView.SESSION_JSON`, `SessionSql`).
const SESSION_JSON: &str = "
    jsonb_build_object(
        'id', s.id, 'date', s.date, 'startTime', s.start_time, 'endTime', s.end_time,
        'hall', jsonb_build_object('id', h.id, 'name', h.name),
        'coaches', (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', e.id, 'name', e.name) ORDER BY e.name, e.id), '[]'::jsonb)
                      FROM session_employees se
                      JOIN employees e ON e.id = se.employee_id
                     WHERE se.session_id = s.id),
        'coachesOverridden', s.is_employee_assignment_overridden,
        'status', upper(s.status::text),
        'rescheduledFrom', CASE WHEN s.is_rescheduled AND s.origin_date <> s.date THEN s.origin_date END,
        'isManual', s.origin_slot_id IS NULL,
        'attendance', CASE WHEN s.status = 'completed' THEN
            (SELECT jsonb_build_object('present', COUNT(*) FILTER (WHERE a.presence = 'present'), 'total', COUNT(*))
               FROM session_attendance a
              WHERE a.session_id = s.id)
        END
    )";

/// Строка занятий группы.
#[derive(sqlx::FromRow)]
struct GroupSessionsRow {
    /// Занятия периода.
    sessions: Json<Vec<GroupSessionSchema>>,
    /// Последнее наступившее неотменённое занятие.
    last: Option<Json<GroupSessionSchema>>,
    /// Ближайшее запланированное занятие.
    next: Option<Json<GroupSessionSchema>>,
}

/// Занятия группы [group_id] текущего филиала организации [ctx] за [from]..[to] включительно во всех
/// статусах и вне периода — последнее наступившее (кроме отменённых) и ближайшее запланированное на момент
/// [now]; «наступило» — по поясу организации. Период проверен маршрутом. `GROUP_NOT_FOUND`, если группы нет.
pub async fn group_sessions(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    group_id: GroupId,
    from: Date,
    to: Date,
    now: Timestamp,
) -> Result<GroupSessionsResponse, AppError> {
    let starts_at = "(s.date + s.start_time) AT TIME ZONE o.timezone";
    let sql = format!(
        "SELECT
             (SELECT COALESCE(jsonb_agg({SESSION_JSON} ORDER BY s.date, s.start_time, s.id), '[]'::jsonb)
                FROM sessions s
                JOIN halls h ON h.id = s.hall_id
               WHERE s.group_id = g.id AND s.org_id = g.org_id AND s.date BETWEEN $4 AND $5) AS sessions,
             (SELECT {SESSION_JSON}
                FROM sessions s
                JOIN halls h ON h.id = s.hall_id
               WHERE s.group_id = g.id AND s.org_id = g.org_id AND s.status <> 'cancelled'
                 AND {starts_at} <= $6
               ORDER BY s.date DESC, s.start_time DESC, s.id DESC
               LIMIT 1) AS last,
             (SELECT {SESSION_JSON}
                FROM sessions s
                JOIN halls h ON h.id = s.hall_id
               WHERE s.group_id = g.id AND s.org_id = g.org_id AND s.status = 'scheduled'
                 AND {starts_at} > $6
               ORDER BY s.date, s.start_time, s.id
               LIMIT 1) AS next
           FROM groups g
           JOIN organizations o ON o.id = g.org_id
          WHERE g.id = $1 AND g.org_id = $2 AND g.branch_id = $3"
    );
    let row: Option<GroupSessionsRow> = sqlx::query_as(&sql)
        .bind(group_id)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(from.to_sqlx())
        .bind(to.to_sqlx())
        .bind(now.to_sqlx())
        .fetch_optional(conn)
        .await?;
    let row = athletica_core::ensure_some!(row, "GROUP_NOT_FOUND", GROUP_NOT_FOUND.get(ctx.lang));
    Ok(GroupSessionsResponse {
        sessions: row.sessions.0,
        last: row.last.map(|it| it.0),
        next: row.next.map(|it| it.0),
    })
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::{EndingSoonReason, SessionStatus};
    use athletica_core::ids::{BranchId, HallId, OrgId, SessionId};
    use athletica_core::testing::{TestDb, employee_ctx};
    use jiff::civil::date;

    use super::*;

    /// «Сегодня» организации (пояс — Москва) в тестах.
    const TODAY: Date = date(2026, 12, 7);

    /// Организация с филиалом контекста и залом в нём.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        hall: HallId,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            sqlx::query("UPDATE organizations SET timezone = 'Europe/Moscow' WHERE id = $1")
                .bind(ctx.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Центр')")
                .bind(ctx.branch_id)
                .bind(ctx.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
            let hall = HallId::generate();
            sqlx::query(
                "INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Большой')",
            )
            .bind(hall)
            .bind(ctx.org_id)
            .bind(ctx.branch_id)
            .execute(&db.pool)
            .await
            .unwrap();
            Self { db, ctx, hall }
        }

        async fn group_in(&self, name: &str, org_id: OrgId, branch_id: BranchId) -> GroupId {
            let id = GroupId::generate();
            sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(org_id)
                .bind(branch_id)
                .bind(name)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn group(&self, name: &str) -> GroupId {
            self.group_in(name, self.ctx.org_id, self.ctx.branch_id)
                .await
        }

        async fn other_branch(&self) -> BranchId {
            let id = BranchId::generate();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Север')")
                .bind(id)
                .bind(self.ctx.org_id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Другая организация с филиалом.
        async fn other_org(&self) -> (OrgId, BranchId) {
            let (org, branch) = (OrgId::generate(), BranchId::generate());
            sqlx::query("INSERT INTO organizations (id, name) VALUES ($1, 'Другая')")
                .bind(org)
                .execute(&self.db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Чужой')")
                .bind(branch)
                .bind(org)
                .execute(&self.db.pool)
                .await
                .unwrap();
            (org, branch)
        }

        async fn discipline(&self, group: GroupId, name: &str) -> DisciplineId {
            let id = DisciplineId::generate();
            sqlx::query("INSERT INTO disciplines (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(name)
                .execute(&self.db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO group_disciplines (group_id, discipline_id) VALUES ($1, $2)")
                .bind(group)
                .bind(id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn coach(&self, group: GroupId, name: &str) -> EmployeeId {
            let id = EmployeeId::generate();
            sqlx::query("INSERT INTO employees (id, org_id, name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(name)
                .execute(&self.db.pool)
                .await
                .unwrap();
            sqlx::query("INSERT INTO group_employees (group_id, employee_id) VALUES ($1, $2)")
                .bind(group)
                .bind(id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Версия слота группы в понедельник [start]:00–[start+1]:00 с периодом [validity].
        async fn slot(&self, group: GroupId, start: i32, validity: &str) {
            sqlx::query(
                "INSERT INTO schedule_slots (org_id, group_id, day_of_week, start_time, end_time, hall_id, validity)
                 VALUES ($1, $2, 'MONDAY', make_time($3, 0, 0), make_time($3 + 1, 0, 0), $4, $5::daterange)",
            )
            .bind(self.ctx.org_id)
            .bind(group)
            .bind(start)
            .bind(self.hall)
            .bind(validity)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        async fn list(&self, query: &GroupListQuery) -> GroupListResponse {
            let mut conn = self.db.pool.acquire().await.unwrap();
            group_list(&self.ctx, &mut conn, query, TODAY)
                .await
                .unwrap()
        }

        async fn names(&self, query: &GroupListQuery) -> Vec<String> {
            self.list(query)
                .await
                .groups
                .into_iter()
                .map(|it| it.name)
                .collect()
        }
    }

    #[tokio::test]
    async fn list_filters_by_name_disciplines_and_coaches() {
        let f = Fixture::new().await;
        let mini = f.group("Мини").await;
        let maxi = f.group("Макси").await;
        f.group("Взрослые").await;
        let (other_org, other_org_branch) = f.other_org().await;
        f.group_in("Мини чужие", other_org, other_org_branch).await;
        let other_branch = f.other_branch().await;
        f.group_in("Мини север", f.ctx.org_id, other_branch).await;
        let judo = f.discipline(mini, "Дзюдо").await;
        let anna = f.coach(maxi, "Анна").await;
        f.coach(mini, "Борис").await;

        let all = f.list(&GroupListQuery::default()).await;
        assert_eq!(all.total, 3);
        assert_eq!(
            all.groups
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            ["Взрослые", "Макси", "Мини"]
        );
        let by_name = GroupListQuery {
            name: Some("  мИ ".into()),
            ..GroupListQuery::default()
        };
        assert_eq!(f.names(&by_name).await, ["Мини"]);
        assert_eq!(f.list(&by_name).await.total, 3, "total без фильтров");
        let blank = GroupListQuery {
            name: Some("   ".into()),
            ..GroupListQuery::default()
        };
        assert_eq!(f.names(&blank).await.len(), 3);
        let by_discipline = GroupListQuery {
            discipline_ids: vec![judo],
            ..GroupListQuery::default()
        };
        assert_eq!(f.names(&by_discipline).await, ["Мини"]);
        let by_coach = GroupListQuery {
            employee_ids: vec![anna],
            ..GroupListQuery::default()
        };
        assert_eq!(f.names(&by_coach).await, ["Макси"]);
        let crossed = GroupListQuery {
            name: Some("макси".into()),
            discipline_ids: vec![judo],
            ..GroupListQuery::default()
        };
        assert!(f.names(&crossed).await.is_empty());

        let mut conn = f.db.pool.acquire().await.unwrap();
        let select = group_select(&f.ctx, &mut conn).await.unwrap();
        assert_eq!(
            select.iter().map(|it| it.name.as_str()).collect::<Vec<_>>(),
            ["Взрослые", "Макси", "Мини"]
        );
    }

    #[tokio::test]
    async fn schedule_shows_version_in_force_and_next_change() {
        let f = Fixture::new().await;
        let mini = f.group("Мини").await;
        f.coach(mini, "Борис").await;
        f.coach(mini, "Анна").await;
        f.slot(mini, 9, "[2026-11-01,2026-12-01)").await;
        f.slot(mini, 10, "[2026-11-01,2026-12-14)").await;
        f.slot(mini, 11, "[2026-12-14,)").await;
        let calm = f.group("Спокойная").await;
        f.slot(calm, 10, "[2026-11-01,)").await;

        let list = f.list(&GroupListQuery::default()).await;
        let item = list.groups.iter().find(|it| it.id == mini).unwrap();
        assert_eq!(
            serde_json::to_value(&item.schedule).unwrap(),
            serde_json::json!([{
                "dayOfWeek": "MONDAY",
                "startAt": "10:00",
                "endAt": "11:00",
                "hallId": f.hall,
                "hallName": "Большой",
                "validity": { "from": "2026-11-01", "to": "2026-12-14" },
            }])
        );
        assert_eq!(item.schedule_change_at, Some(LocalDate(date(2026, 12, 14))));
        assert_eq!(
            item.employees
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            ["Анна", "Борис"]
        );
        let calm_item = list.groups.iter().find(|it| it.id == calm).unwrap();
        assert_eq!(calm_item.schedule_change_at, None);
    }

    #[tokio::test]
    async fn detail_collects_relations_and_hides_other_branch() {
        let f = Fixture::new().await;
        let mini = f.group("Мини").await;
        f.discipline(mini, "Самбо").await;
        f.discipline(mini, "Дзюдо").await;
        f.coach(mini, "Анна").await;
        f.slot(mini, 10, "[2026-11-01,)").await;
        let mut conn = f.db.pool.acquire().await.unwrap();
        let detail = group_detail(&f.ctx, &mut conn, mini, TODAY).await.unwrap();
        assert_eq!(detail.name, "Мини");
        assert!(detail.shown_in_widgets);
        assert_eq!(
            detail
                .disciplines
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            ["Дзюдо", "Самбо"]
        );
        assert_eq!(detail.employees.len(), 1);
        assert_eq!(detail.schedule.len(), 1);
        assert_eq!(detail.schedule_change_at, None);

        let empty = f.group("Пустая").await;
        let detail = group_detail(&f.ctx, &mut conn, empty, TODAY).await.unwrap();
        assert!(
            detail.schedule.is_empty()
                && detail.disciplines.is_empty()
                && detail.employees.is_empty()
        );

        let other_branch = EmployeeCtx {
            branch_id: f.other_branch().await,
            ..f.ctx.clone()
        };
        let other_org = employee_ctx(f.other_org().await.0);
        for ctx in [other_branch, other_org] {
            let error = group_detail(&ctx, &mut conn, mini, TODAY)
                .await
                .unwrap_err();
            assert_eq!(error.to_string(), "GROUP_NOT_FOUND: Группа не найдена");
        }
    }

    /// Состав группы: клиенты, абонементы, посещения и баланс.
    impl Fixture {
        async fn member(&self, group: GroupId, name: &str) -> ClientId {
            let id = ClientId::generate();
            sqlx::query(
                "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')",
            )
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(name)
            .execute(&self.db.pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO enrollments (client_id, group_id) VALUES ($1, $2)")
                .bind(id)
                .bind(group)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Абонемент группы [group] клиента [client] в состоянии [state]; у активного — срок [term] от
        /// `TODAY`: начало и конец в днях со знаком.
        async fn membership(
            &self,
            client: ClientId,
            group: GroupId,
            state: &str,
            term: Option<(i32, i32)>,
            remaining: Option<i32>,
        ) -> MembershipId {
            let term = term.map(|(start, end)| {
                (
                    TODAY.checked_add(jiff::Span::new().days(start)).unwrap(),
                    TODAY.checked_add(jiff::Span::new().days(end)).unwrap(),
                )
            });
            let id: MembershipId = sqlx::query_scalar(
                "WITH s AS (
                     INSERT INTO sales (org_id, client_id, sold_on) VALUES ($1, $2, DATE '2026-11-01') RETURNING id),
                 i AS (
                     INSERT INTO sale_items (sale_id, kind, name, quantity, unit_price, amount)
                     SELECT id, 'membership', 'Мини 8', 1, 0, 0 FROM s RETURNING id)
                 INSERT INTO memberships (org_id, client_id, name, state, activation_mode, duration_value,
                                          duration_unit, close_mode, issued_on, sale_item_id, start_date, end_date,
                                          sessions_total, sessions_remaining)
                 SELECT $1, $2, 'Мини 8', $3, CASE WHEN $3 = 'ACTIVE' THEN 'IMMEDIATE' ELSE 'ON_FIRST_VISIT' END,
                        1, 'MONTH', 'MANUAL', DATE '2026-11-01', i.id, $4, $5, 8, $6
                 FROM i RETURNING id",
            )
            .bind(self.ctx.org_id)
            .bind(client)
            .bind(state)
            .bind(term.map(|it| it.0.to_sqlx()))
            .bind(term.map(|it| it.1.to_sqlx()))
            .bind(remaining)
            .fetch_one(&self.db.pool)
            .await
            .unwrap();
            sqlx::query("INSERT INTO membership_groups (membership_id, group_id) VALUES ($1, $2)")
                .bind(id)
                .bind(group)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Проведённое занятие группы, на котором клиент [client] пришёл без списания.
        async fn unpaid_visit(&self, client: ClientId, group: GroupId) {
            let session = SessionId::generate();
            sqlx::query(
                "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id, status)
                 VALUES ($1, $2, $3, DATE '2026-12-01', '10:00', '11:00', $4, 'completed')",
            )
            .bind(session)
            .bind(self.ctx.org_id)
            .bind(group)
            .bind(self.hall)
            .execute(&self.db.pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO session_attendance (session_id, client_id, kind, presence) VALUES ($1, $2, 'regular', 'present')",
            )
            .bind(session)
            .bind(client)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        /// Отрицательный баланс клиента [client]: долг [minor] копеек одной корректировкой главной книги.
        async fn debt(&self, client: ClientId, minor: i64) {
            sqlx::query(
                "WITH adv AS (
                     INSERT INTO ledger_accounts (org_id, kind, client_id) VALUES ($1, 'advance', $2) RETURNING id),
                 adj AS (
                     INSERT INTO ledger_accounts (org_id, kind) VALUES ($1, 'adjustment') RETURNING id),
                 t AS (
                     INSERT INTO ledger_transactions (org_id, kind, occurred_on)
                     VALUES ($1, 'adjustment', DATE '2026-01-01') RETURNING id)
                 INSERT INTO ledger_postings (transaction_id, account_id, amount)
                 SELECT t.id, adv.id, $3::numeric FROM t, adv
                 UNION ALL
                 SELECT t.id, adj.id, -$3::numeric FROM t, adj",
            )
            .bind(self.ctx.org_id)
            .bind(client)
            .bind(Decimal::new(minor, 2))
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        async fn roster(&self, group: GroupId) -> Vec<GroupRosterClient> {
            let mut conn = self.db.pool.acquire().await.unwrap();
            let now = "2026-12-07T09:00:00Z".parse().unwrap();
            group_roster(&self.ctx, &mut conn, group, now)
                .await
                .unwrap()
                .clients
        }
    }

    #[tokio::test]
    async fn roster_chooses_membership_and_attention() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let other_group = f.group("Макси").await;

        let calm = f.member(group, "Аня").await;
        let calm_membership = f
            .membership(calm, group, "ACTIVE", Some((-10, 20)), Some(5))
            .await;
        f.membership(calm, group, "INACTIVE", None, Some(8)).await;
        let ending = f.member(group, "Борис").await;
        f.membership(ending, group, "ACTIVE", Some((-20, 7)), Some(5))
            .await;
        let last = f.member(group, "Вера").await;
        f.membership(last, group, "ACTIVE", Some((-20, 20)), Some(1))
            .await;
        let pending = f.member(group, "Глеб").await;
        f.membership(pending, group, "ACTIVE", Some((-20, -1)), Some(3))
            .await;
        let foreign = f.member(group, "Дина").await;
        f.membership(foreign, other_group, "ACTIVE", Some((-10, 20)), Some(5))
            .await;
        let debtor = f.member(group, "Ева").await;
        f.membership(debtor, group, "ACTIVE", Some((-10, 20)), Some(5))
            .await;
        f.unpaid_visit(debtor, group).await;
        let owes = f.member(group, "Жора").await;
        f.debt(owes, 10_000).await;
        let exhausted = f.member(group, "Зоя").await;
        f.membership(exhausted, group, "ACTIVE", Some((-10, 20)), Some(0))
            .await;
        f.unpaid_visit(exhausted, group).await;
        let left = f.member(group, "Игорь").await;
        sqlx::query(
            "UPDATE enrollments SET left_at = TIMESTAMPTZ '2026-12-01 10:00Z' WHERE client_id = $1",
        )
        .bind(left)
        .execute(&f.db.pool)
        .await
        .unwrap();

        let roster = f.roster(group).await;
        let summary: Vec<(&str, Option<GroupClientAttention>)> = roster
            .iter()
            .map(|it| (it.name.as_str(), it.attention))
            .collect();
        assert_eq!(
            summary,
            [
                ("Ева", Some(GroupClientAttention::Debt)),
                ("Жора", Some(GroupClientAttention::Debt)),
                ("Зоя", Some(GroupClientAttention::Debt)),
                ("Глеб", Some(GroupClientAttention::NoMembership)),
                ("Дина", Some(GroupClientAttention::NoMembership)),
                ("Борис", Some(GroupClientAttention::MembershipEnding)),
                ("Вера", Some(GroupClientAttention::MembershipEnding)),
                ("Аня", None),
            ]
        );
        let anna = roster.iter().find(|it| it.id == calm).unwrap();
        let membership = anna.membership.as_ref().unwrap();
        assert_eq!(membership.id, calm_membership);
        assert!(membership.activated && anna.has_next_membership);
        let boris = roster.iter().find(|it| it.id == ending).unwrap();
        assert_eq!(
            boris.membership.as_ref().unwrap().ending_soon,
            [EndingSoonReason::ByDate]
        );
        let vera = roster.iter().find(|it| it.id == last).unwrap();
        assert_eq!(
            vera.membership.as_ref().unwrap().ending_soon,
            [EndingSoonReason::BySessions]
        );
        let gleb = roster.iter().find(|it| it.id == pending).unwrap();
        assert!(gleb.membership.as_ref().unwrap().close_pending);
        assert!(
            roster
                .iter()
                .find(|it| it.id == foreign)
                .unwrap()
                .membership
                .is_none()
        );
        let eva = roster.iter().find(|it| it.id == debtor).unwrap();
        assert_eq!(eva.unpaid_sessions, 1);
        assert!(
            eva.can_repay,
            "долг на активном абонементе с остатком можно погасить"
        );
        let zoya = roster.iter().find(|it| it.id == exhausted).unwrap();
        assert!(!zoya.can_repay, "с исчерпанным остатком погасить нельзя");
        let zhora = roster.iter().find(|it| it.id == owes).unwrap();
        assert_eq!(zhora.balance, Money::new(-10_000, f.ctx.currency));
        assert!(!zhora.can_repay);
    }

    /// Попадает ли занятие [session] в период всего декабря.
    async fn response_has(f: &Fixture, group: GroupId, session: SessionId) -> bool {
        f.group_sessions_at(
            group,
            date(2026, 12, 1),
            date(2026, 12, 31),
            "2026-12-07T12:00:00Z",
        )
        .await
        .sessions
        .iter()
        .any(|it| it.id == session)
    }

    #[tokio::test]
    async fn roster_of_active_membership_beats_closing_one_and_needs_branch() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let client = f.member(group, "Аня").await;
        f.membership(client, group, "ACTIVE", Some((-40, -1)), Some(3))
            .await;
        let current = f
            .membership(client, group, "ACTIVE", Some((-1, 30)), Some(8))
            .await;
        let roster = f.roster(group).await;
        assert_eq!(roster[0].membership.as_ref().unwrap().id, current);
        assert_eq!(roster[0].attention, None);

        let empty = f.group("Пустая").await;
        assert!(f.roster(empty).await.is_empty());

        let mut conn = f.db.pool.acquire().await.unwrap();
        let other_branch = EmployeeCtx {
            branch_id: f.other_branch().await,
            ..f.ctx.clone()
        };
        let error = group_roster(&other_branch, &mut conn, group, Timestamp::UNIX_EPOCH)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "GROUP_NOT_FOUND");
    }

    /// Занятия группы.
    impl Fixture {
        /// Занятие группы [group] на [day] декабря в [start]:00 со статусом [status]; возвращает идентификатор.
        async fn session(&self, group: GroupId, day: i8, start: i32, status: &str) -> SessionId {
            let id = SessionId::generate();
            sqlx::query(
                "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id, status)
                 VALUES ($1, $2, $3, $4, make_time($5, 0, 0), make_time($5 + 1, 0, 0), $6, $7::session_status)",
            )
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(group)
            .bind(date(2026, 12, day).to_sqlx())
            .bind(start)
            .bind(self.hall)
            .bind(status)
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn group_sessions_at(
            &self,
            group: GroupId,
            from: Date,
            to: Date,
            now: &str,
        ) -> GroupSessionsResponse {
            let mut conn = self.db.pool.acquire().await.unwrap();
            group_sessions(&self.ctx, &mut conn, group, from, to, now.parse().unwrap())
                .await
                .unwrap()
        }
    }

    #[tokio::test]
    async fn sessions_of_period_with_last_and_next() {
        let f = Fixture::new().await;
        let group = f.group("Мини").await;
        let early = f.session(group, 1, 10, "completed").await;
        let done = f.session(group, 7, 10, "completed").await;
        let cancelled = f.session(group, 7, 15, "cancelled").await;
        let upcoming = f.session(group, 7, 18, "scheduled").await;
        let late = f.session(group, 20, 10, "scheduled").await;
        let coach = f.coach(group, "Анна").await;
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(done)
            .bind(coach)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let response = f
            .group_sessions_at(
                group,
                date(2026, 12, 5),
                date(2026, 12, 10),
                "2026-12-07T12:30:00Z",
            )
            .await;
        assert_eq!(
            response.sessions.iter().map(|it| it.id).collect::<Vec<_>>(),
            [done, cancelled, upcoming]
        );
        let first = &response.sessions[0];
        assert_eq!(first.status, SessionStatus::Completed);
        assert_eq!(first.coaches.len(), 1);
        assert_eq!(first.hall.name, "Большой");
        assert!(first.is_manual && first.rescheduled_from.is_none());
        assert_eq!(
            first.attendance.as_ref().map(|it| (it.present, it.total)),
            Some((0, 0))
        );
        assert!(
            response.sessions[2].attendance.is_none(),
            "посещаемость только у проведённого"
        );
        assert_eq!(
            response.last.map(|it| it.id),
            Some(done),
            "отменённое в 15:00 МСК пропущено"
        );
        assert_eq!(response.next.map(|it| it.id), Some(upcoming));

        let before = f
            .group_sessions_at(
                group,
                date(2026, 12, 1),
                date(2026, 12, 1),
                "2026-11-30T00:00:00Z",
            )
            .await;
        assert_eq!(
            before.sessions.iter().map(|it| it.id).collect::<Vec<_>>(),
            [early]
        );
        assert!(before.last.is_none());
        assert_eq!(
            before.next.map(|it| it.id),
            Some(upcoming),
            "проведённое 1 декабря — не ближайшее"
        );
        assert!(response_has(&f, group, late).await);

        let empty = f.group("Пустая").await;
        let none = f
            .group_sessions_at(
                empty,
                date(2026, 12, 1),
                date(2026, 12, 31),
                "2026-12-07T12:00:00Z",
            )
            .await;
        assert!(none.sessions.is_empty() && none.last.is_none() && none.next.is_none());

        let mut conn = f.db.pool.acquire().await.unwrap();
        let other_org = employee_ctx(f.other_org().await.0);
        let error = group_sessions(
            &other_org,
            &mut conn,
            group,
            TODAY,
            TODAY,
            Timestamp::UNIX_EPOCH,
        )
        .await
        .unwrap_err();
        assert_eq!(error.code(), "GROUP_NOT_FOUND");
    }
}
