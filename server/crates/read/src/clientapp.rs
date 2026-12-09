//! Проекции кабинета клиента — аналог `read/clientapp`.
//!
//! Приглашения и профили читаются по аккаунту ([`ClientAccountCtx`]), данные клиента — по профилю
//! ([`ClientProfileCtx`]). Каждый запрос данных клиента сам проверяет подключённый доступ
//! ([`CONNECTED_ACCESS_IDS`]: `$1` — аккаунт, `$2` — организация, `$3` — клиент): нет доступа —
//! `CLIENT_NOT_FOUND`, одинаково для чужого и несуществующего клиента. Признаки абонементов (`ActiveStatus`)
//! считаются в Rust, как в Kotlin; «сегодня» — дата момента `now` в поясе организации.

use api::generated::models::{
    ClientAppBalanceResponse, ClientAppHomeResponse, ClientAppInvitationSchema,
    ClientAppInvitationsResponse, ClientAppMembershipDebitSchema, ClientAppMembershipFreezeSchema,
    ClientAppMembershipSchema, ClientAppMembershipState, ClientAppMembershipsResponse,
    ClientAppMovedFromSchema, ClientAppProfileSchema, ClientAppProfilesResponse,
    ClientAppScheduleResponse, ClientAppScheduleSessionSchema, ClientAppSessionSchema,
    ClientAppSessionsResponse, ClientAppVisitSchema, ClientAppVisitsResponse, ScheduleCoachSchema,
};
use athletica_core::auth::{CONNECTED_ACCESS_IDS, ClientAccountCtx, ClientProfileCtx, IN_SESSION};
use athletica_core::enums::{AttendancePresence, SessionStatus};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppSessionId, ClientId, MembershipId, OrgId, SessionId};
use athletica_core::subscription::ActiveStatus;
use athletica_core::time::{Instant, LocalDate, LocalTime};
use i18n::clientapp::CLIENT_NOT_FOUND;
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;

use crate::clients::{CertificateRow, MedicalCertificateRow, certificate_select};
use crate::employees::user_agent_info;
use crate::session_sql::COACHES_JSON;

/// «Сегодня» организации профиля на момент `$4`, если доступ подключён.
const TODAY_SQL: &str = "SELECT (CAST($4 AS timestamptz) AT TIME ZONE o.timezone)::date AS today
    FROM organizations o
    WHERE o.id = $2 AND EXISTS (";

/// Занятие `s` в поясе организации `o` началось к моменту `$4`.
const HAS_STARTED: &str =
    "(s.date + s.start_time) AT TIME ZONE o.timezone <= CAST($4 AS timestamptz)";

/// Перенос: занятие расписания стоит не на предписанные слотом дату и время.
const MOVED: &str =
    "s.is_rescheduled AND (s.origin_date, ss.start_time) IS DISTINCT FROM (s.date, s.start_time)";

/// Ошибка `CLIENT_NOT_FOUND` на языке профиля [profile].
fn client_not_found(profile: &ClientProfileCtx) -> AppError {
    AppError::domain("CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(profile.lang))
}

/// Модель ответа из JSON [response], собранного SQL проекции [what].
fn decode<T: serde::de::DeserializeOwned>(
    what: &str,
    value: serde_json::Value,
) -> Result<T, AppError> {
    serde_json::from_value(value)
        .map_err(|err| AppError::Internal(anyhow::anyhow!("{what}: {err}")))
}

/// Приглашения аккаунта [account] по организациям — без имён клиентов, с их числом; только организации с
/// включённым кабинетом и активные клиенты.
pub async fn invitations(
    account: &ClientAccountCtx,
    conn: &mut PgConnection,
) -> Result<ClientAppInvitationsResponse, AppError> {
    let rows: Vec<(OrgId, String, jiff_sqlx::Timestamp, i32)> = sqlx::query_as(
        "SELECT o.id AS org_id, o.name AS org_name, max(a.invited_at) AS invited_at, count(*)::int AS client_count
         FROM client_app_accounts acc
         JOIN client_app_access a ON a.phone_digits = acc.phone_digits AND a.status = 'INVITED'
         JOIN organizations o ON o.id = a.org_id AND o.client_app_enabled
         JOIN clients c ON c.id = a.client_id AND c.org_id = a.org_id AND c.state = 'ACTIVE'
         WHERE acc.id = $1 AND acc.deleted_at IS NULL
         GROUP BY o.id, o.name
         ORDER BY invited_at DESC, o.id",
    )
    .bind(account.account_id)
    .fetch_all(conn)
    .await?;
    Ok(ClientAppInvitationsResponse {
        invitations: rows
            .into_iter()
            .map(
                |(org_id, org_name, invited_at, client_count)| ClientAppInvitationSchema {
                    org_id,
                    org_name,
                    invited_at: Instant(invited_at.to_jiff()),
                    client_count,
                },
            )
            .collect(),
    })
}

/// Подключённые профили аккаунта [account] и число организаций с новыми приглашениями — одним SQL: строки
/// профилей и счётчик в каждой; без профилей — одна строка только со счётчиком.
pub async fn profiles(
    account: &ClientAccountCtx,
    conn: &mut PgConnection,
) -> Result<ClientAppProfilesResponse, AppError> {
    type Row = (
        Option<OrgId>,
        Option<String>,
        Option<ClientId>,
        Option<String>,
        i32,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "WITH visible AS (
             SELECT a.status, o.id AS org_id, o.name AS org_name, c.id AS client_id, c.name AS client_name
             FROM client_app_accounts acc
             JOIN client_app_access a ON a.phone_digits = acc.phone_digits AND a.status IN ('INVITED', 'CONNECTED')
             JOIN organizations o ON o.id = a.org_id AND o.client_app_enabled
             JOIN clients c ON c.id = a.client_id AND c.org_id = a.org_id AND c.state = 'ACTIVE'
             WHERE acc.id = $1 AND acc.deleted_at IS NULL
         ), invitations AS (
             SELECT count(DISTINCT org_id)::int AS new_invitations FROM visible WHERE status = 'INVITED'
         )
         SELECT p.org_id, p.org_name, p.client_id, p.client_name, i.new_invitations
         FROM invitations i
         LEFT JOIN visible p ON p.status = 'CONNECTED'
         ORDER BY p.org_name, p.org_id, p.client_name, p.client_id",
    )
    .bind(account.account_id)
    .fetch_all(conn)
    .await?;
    let new_invitations = rows.first().map_or(0, |it| it.4);
    Ok(ClientAppProfilesResponse {
        profiles: rows
            .into_iter()
            .filter_map(|(org_id, org_name, client_id, client_name, _)| {
                Some(ClientAppProfileSchema {
                    org_id: org_id?,
                    org_name: org_name?,
                    client_id: client_id?,
                    client_name: client_name?,
                })
            })
            .collect(),
        new_invitations,
    })
}

/// Главная профиля [profile]: имя клиента и название организации.
pub async fn home(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
) -> Result<ClientAppHomeResponse, AppError> {
    let row: Option<(String, String)> = sqlx::query_as(&format!(
        "SELECT c.name AS client_name, o.name AS org_name
         FROM clients c JOIN organizations o ON o.id = c.org_id
         WHERE c.id = $3 AND c.org_id = $2 AND EXISTS ({CONNECTED_ACCESS_IDS})"
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .fetch_optional(conn)
    .await?;
    let (client_name, org_name) = row.ok_or_else(|| client_not_found(profile))?;
    Ok(ClientAppHomeResponse {
        client_name,
        org_name,
    })
}

/// Денежное выражение SQL [expression] как JSON-объект `Money`; валюта — параметр `$4` (`moneyJsonSql`).
fn money_json(expression: &str) -> String {
    format!(
        "jsonb_build_object('minorUnits', (({expression}) * 100)::bigint, 'currency', $4::text)"
    )
}

/// Баланс профиля [profile] одним SQL по счетам аванса и долга клиента. Неоплаченные занятия — проведённые с
/// отметкой «пришёл» без действующего списания, во всех филиалах. Операции, не изменившие баланс (погашение долга
/// из аванса), в истории не показываются — в отличие от лицевого счёта в CRM; примечания операций не отдаются.
pub async fn balance(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
) -> Result<ClientAppBalanceResponse, AppError> {
    let response: Option<Json<serde_json::Value>> = sqlx::query_scalar(&format!(
        "WITH entries AS (
             SELECT t.id, t.kind, t.occurred_on, t.created_at, -SUM(p.amount) AS change
             FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
             JOIN ledger_transactions t ON t.id = p.transaction_id AND t.org_id = a.org_id
             WHERE a.org_id = $2 AND a.client_id = $3 AND a.kind IN ('advance', 'receivable')
             GROUP BY t.id
         )
         SELECT jsonb_build_object(
             'balance', {balance},
             'unpaidSessions', (
                 SELECT COUNT(*) FROM session_attendance sa JOIN sessions s ON s.id = sa.session_id
                 WHERE sa.client_id = $3 AND sa.presence = 'present' AND s.org_id = $2 AND s.status = 'completed'
                   AND NOT EXISTS (SELECT 1 FROM membership_debits d
                                   WHERE d.session_id = s.id AND d.client_id = sa.client_id AND d.reversed_at IS NULL)
             ),
             'entries', COALESCE((SELECT jsonb_agg(jsonb_build_object(
                 'id', id, 'occurredOn', occurred_on, 'kind', upper(kind), 'amount', {amount}
             ) ORDER BY occurred_on DESC, created_at DESC, id DESC) FROM entries WHERE change <> 0), '[]')
         ) AS response
         WHERE EXISTS ({CONNECTED_ACCESS_IDS})",
        balance = money_json("(SELECT balance FROM clients WHERE id = $3 AND org_id = $2)"),
        amount = money_json("change"),
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(profile.currency.code())
    .fetch_optional(conn)
    .await?;
    decode(
        "баланс кабинета",
        response.ok_or_else(|| client_not_found(profile))?.0,
    )
}

/// «Сегодня» организации профиля [profile] на момент [now]; нет подключённого доступа — `CLIENT_NOT_FOUND`.
async fn today(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<Date, AppError> {
    let today: Option<jiff_sqlx::Date> =
        sqlx::query_scalar(&format!("{TODAY_SQL}{CONNECTED_ACCESS_IDS})"))
            .bind(profile.account_id)
            .bind(profile.org_id)
            .bind(profile.client_id)
            .bind(now.to_sqlx())
            .fetch_optional(conn)
            .await?;
    Ok(today.ok_or_else(|| client_not_found(profile))?.to_jiff())
}

/// Строка абонемента кабинета.
#[derive(sqlx::FromRow)]
struct MembershipRow {
    /// Абонемент.
    id: MembershipId,
    /// Название.
    name: String,
    /// Состояние — имя константы Kotlin.
    state: String,
    /// Занятий всего; `None` — безлимит.
    sessions_total: Option<i32>,
    /// Занятий осталось.
    sessions_remaining: Option<i32>,
    /// Начало срока.
    start_date: Option<jiff_sqlx::Date>,
    /// Конец срока.
    end_date: Option<jiff_sqlx::Date>,
    /// Дата отложенной активации.
    activate_on: Option<jiff_sqlx::Date>,
    /// Начало заморозки.
    freeze_start: Option<jiff_sqlx::Date>,
    /// Конец заморозки.
    freeze_end: Option<jiff_sqlx::Date>,
    /// Дата закрытия.
    closed_on: Option<jiff_sqlx::Date>,
    /// Действующие списания.
    debits: Json<Vec<ClientAppMembershipDebitSchema>>,
}

impl MembershipRow {
    /// Абонемент ответа с признаками «заканчивается» и «закончился» на дату [today].
    fn into_schema(self, today: Date) -> Result<ClientAppMembershipSchema, AppError> {
        let state: ClientAppMembershipState = decode(
            "состояние абонемента",
            serde_json::Value::String(self.state),
        )?;
        let date = |it: Option<jiff_sqlx::Date>| it.map(|it| it.to_jiff());
        let (start, end, remaining) = (
            date(self.start_date),
            date(self.end_date),
            self.sessions_remaining,
        );
        let freeze_end = date(self.freeze_end).filter(|it| *it >= today);
        let status = match (state, start, end) {
            (ClientAppMembershipState::Active, Some(start), Some(end)) => {
                Some(ActiveStatus::of(start, end, remaining, today))
            }
            _ => None,
        };
        Ok(ClientAppMembershipSchema {
            id: self.id,
            name: self.name,
            state,
            sessions_total: self.sessions_total,
            sessions_remaining: remaining,
            start_date: start.map(LocalDate),
            end_date: end.map(LocalDate),
            activate_on: date(self.activate_on)
                .filter(|_| state == ClientAppMembershipState::Inactive)
                .map(LocalDate),
            ending_soon: status
                .as_ref()
                .map(|it| it.ending_soon.clone())
                .unwrap_or_default(),
            ended: status.is_some_and(|it| it.close_pending),
            freeze: date(self.freeze_start).zip(freeze_end).map(|(start, end)| {
                ClientAppMembershipFreezeSchema {
                    start_date: LocalDate(start),
                    end_date: LocalDate(end),
                }
            }),
            closed_on: date(self.closed_on).map(LocalDate),
            debits: self.debits.0,
        })
    }
}

/// Абонементы профиля [profile] с действующими списаниями на момент [now]: активные, затем неактивированные, затем
/// прочие, свежие выше.
pub async fn memberships(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<ClientAppMembershipsResponse, AppError> {
    let today = today(profile, conn, now).await?;
    let rows: Vec<MembershipRow> = sqlx::query_as(&format!(
        "SELECT m.id, m.name, m.state::text AS state, m.sessions_total, m.sessions_remaining, m.start_date,
                m.end_date, m.activate_on, m.freeze_start, m.freeze_end, m.closed_on,
                COALESCE((
                    SELECT jsonb_agg(jsonb_build_object('sessionId', s.id, 'sessionDate', s.date, 'groupName', g.name)
                                     ORDER BY s.date DESC, s.start_time DESC, d.id DESC)
                    FROM membership_debits d
                    JOIN sessions s ON s.id = d.session_id AND s.org_id = m.org_id
                    LEFT JOIN groups g ON g.id = s.group_id
                    WHERE d.membership_id = m.id AND d.reversed_at IS NULL
                ), '[]') AS debits
         FROM memberships m
         WHERE m.org_id = $2 AND m.client_id = $3 AND EXISTS ({CONNECTED_ACCESS_IDS})
         ORDER BY CASE m.state WHEN 'ACTIVE' THEN 0 WHEN 'INACTIVE' THEN 1 ELSE 2 END,
                  m.issued_on DESC, m.created_at DESC, m.id DESC"
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .fetch_all(conn)
    .await?;
    Ok(ClientAppMembershipsResponse {
        memberships: rows
            .into_iter()
            .map(|it| it.into_schema(today))
            .collect::<Result<_, _>>()?,
    })
}

/// Строка занятия расписания кабинета.
#[derive(sqlx::FromRow)]
struct ScheduleRow {
    /// Занятие.
    id: SessionId,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Статус.
    status: SessionStatus,
    /// Группа.
    group_name: Option<String>,
    /// Зал.
    hall_name: String,
    /// Тренеры занятия по имени.
    coaches: Json<Vec<ScheduleCoachSchema>>,
    /// Занятие началось.
    has_started: bool,
    /// Перенос: дата по расписанию.
    moved_from_date: Option<jiff_sqlx::Date>,
    /// Перенос: время по расписанию.
    moved_from_time: Option<jiff_sqlx::Time>,
    /// Момент действующего «Не придём».
    notice_at: Option<jiff_sqlx::Timestamp>,
}

impl ScheduleRow {
    /// Занятие ответа.
    fn into_schema(self) -> ClientAppScheduleSessionSchema {
        ClientAppScheduleSessionSchema {
            session_id: self.id,
            date: LocalDate(self.date.to_jiff()),
            start_time: LocalTime(self.start_time.to_jiff()),
            end_time: LocalTime(self.end_time.to_jiff()),
            group_name: self.group_name,
            hall_name: self.hall_name,
            coaches: self.coaches.0.into_iter().map(|it| it.name).collect(),
            status: self.status,
            moved_from: self
                .moved_from_date
                .zip(self.moved_from_time)
                .map(|(date, time)| ClientAppMovedFromSchema {
                    date: LocalDate(date.to_jiff()),
                    start_time: LocalTime(time.to_jiff()),
                }),
            has_started: self.has_started,
            absence_notice_at: self.notice_at.map(|it| Instant(it.to_jiff())),
        }
    }
}

/// Занятия клиента профиля по условию [condition] с хвостом [tail]: `$4` — момент запроса; клиент числится на
/// занятии ([`IN_SESSION`]), доступ подключён.
fn sessions_sql(condition: &str, tail: &str) -> String {
    format!(
        "SELECT s.id, s.date, s.start_time, s.end_time, s.status, g.name AS group_name, h.name AS hall_name,
                {COACHES_JSON} AS coaches,
                {HAS_STARTED} AS has_started,
                CASE WHEN ss.id IS NOT NULL AND {MOVED} THEN s.origin_date END AS moved_from_date,
                CASE WHEN ss.id IS NOT NULL AND {MOVED} THEN ss.start_time END AS moved_from_time,
                n.created_at AS notice_at
         FROM sessions s
         JOIN organizations o ON o.id = s.org_id
         JOIN halls h ON h.id = s.hall_id
         LEFT JOIN groups g ON g.id = s.group_id
         LEFT JOIN schedule_slots ss ON ss.id = s.origin_slot_id
         LEFT JOIN client_app_absence_notices n ON n.session_id = s.id AND n.client_id = $3 AND n.cancelled_at IS NULL
         WHERE s.org_id = $2 AND {IN_SESSION} AND {condition} AND EXISTS ({CONNECTED_ACCESS_IDS})
         ORDER BY s.date, s.start_time, s.id
         {tail}"
    )
}

/// Расписание профиля [profile] на неделю, в которую попадает [week_of] (`None` — текущая неделя организации на
/// момент [now]), и ближайшее не начавшееся запланированное занятие.
pub async fn schedule(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
    week_of: Option<Date>,
    now: Timestamp,
) -> Result<ClientAppScheduleResponse, AppError> {
    let today = today(profile, conn, now).await?;
    let day = week_of.unwrap_or(today);
    let week_start = day - i64::from(day.weekday().to_monday_zero_offset()).days();
    let sessions: Vec<ScheduleRow> = sqlx::query_as(&sessions_sql("s.date BETWEEN $5 AND $6", ""))
        .bind(profile.account_id)
        .bind(profile.org_id)
        .bind(profile.client_id)
        .bind(now.to_sqlx())
        .bind(week_start.to_sqlx())
        .bind((week_start + 6.days()).to_sqlx())
        .fetch_all(&mut *conn)
        .await?;
    let next: Option<ScheduleRow> = sqlx::query_as(&sessions_sql(
        &format!("s.status = 'scheduled' AND NOT {HAS_STARTED}"),
        "LIMIT 1",
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(now.to_sqlx())
    .fetch_optional(conn)
    .await?;
    Ok(ClientAppScheduleResponse {
        week_start: LocalDate(week_start),
        today: LocalDate(today),
        sessions: sessions.into_iter().map(ScheduleRow::into_schema).collect(),
        next: next.map(ScheduleRow::into_schema),
    })
}

/// История посещений профиля [profile] за месяц, в который попадает [month_of] (`None` — текущий месяц организации
/// на момент [now]): проведённые занятия с отметкой «был» / «не был» и даты занятий впереди (с «сегодня», без
/// отметки, не отменённых). Метки и заметки сотрудников не отдаются.
pub async fn visits(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
    month_of: Option<Date>,
    now: Timestamp,
) -> Result<ClientAppVisitsResponse, AppError> {
    let today = today(profile, conn, now).await?;
    let month_start = month_of.unwrap_or(today).first_of_month();
    type Row = (
        SessionId,
        jiff_sqlx::Date,
        jiff_sqlx::Time,
        Option<String>,
        Option<AttendancePresence>,
    );
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT s.id, s.date, s.start_time, g.name AS group_name, a.presence AS presence
         FROM session_attendance a
         JOIN sessions s ON s.id = a.session_id
         LEFT JOIN groups g ON g.id = s.group_id
         WHERE s.org_id = $2 AND a.client_id = $3 AND s.status = 'completed'
           AND s.date BETWEEN $4 AND $5 AND a.presence IS NOT NULL
           AND EXISTS ({CONNECTED_ACCESS_IDS})
         UNION ALL
         SELECT s.id, s.date, s.start_time, NULL, NULL
         FROM sessions s
         WHERE s.org_id = $2 AND s.status <> 'cancelled' AND s.date BETWEEN GREATEST($4, $6) AND $5
           AND {IN_SESSION}
           AND NOT EXISTS (SELECT 1 FROM session_attendance pa
                           WHERE pa.session_id = s.id AND pa.client_id = $3 AND pa.presence IS NOT NULL)
           AND EXISTS ({CONNECTED_ACCESS_IDS})
         ORDER BY 2, 3, 1"
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(month_start.to_sqlx())
    .bind(month_start.last_of_month().to_sqlx())
    .bind(today.to_sqlx())
    .fetch_all(conn)
    .await?;
    let mut visits = Vec::new();
    let mut planned: Vec<LocalDate> = Vec::new();
    for (session_id, date, start_time, group_name, presence) in rows {
        let date = LocalDate(date.to_jiff());
        match presence {
            Some(presence) => visits.push(ClientAppVisitSchema {
                session_id,
                date,
                start_time: LocalTime(start_time.to_jiff()),
                group_name,
                presence,
            }),
            None if !planned.contains(&date) => planned.push(date),
            None => {}
        }
    }
    let present_count = visits
        .iter()
        .filter(|it| it.presence == AttendancePresence::Present)
        .count();
    Ok(ClientAppVisitsResponse {
        month_start: LocalDate(month_start),
        visits,
        present_count: i32::try_from(present_count).unwrap_or(i32::MAX),
        planned,
        today: LocalDate(today),
    })
}

/// Справка клиента профиля [profile] с состоянием на дату момента [now] в поясе организации; `None` — настройка
/// «Медицинские справки» выключена. Нет подключённого доступа — `CLIENT_NOT_FOUND`.
pub async fn medical_certificate(
    profile: &ClientProfileCtx,
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<Option<MedicalCertificateRow>, AppError> {
    let row: Option<CertificateRow> = sqlx::query_as(&format!(
        "{} WHERE c.id = $3 AND c.org_id = $2 AND EXISTS ({CONNECTED_ACCESS_IDS})",
        certificate_select("$4")
    ))
    .bind(profile.account_id)
    .bind(profile.org_id)
    .bind(profile.client_id)
    .bind(now.to_sqlx())
    .fetch_optional(conn)
    .await?;
    Ok(row
        .ok_or_else(|| client_not_found(profile))?
        .into_certificate())
}

/// Сеансы аккаунта [account] с активностью после [since], от недавних к давним, и номер аккаунта — одним SQL:
/// действующий аккаунт с присоединёнными сеансами (`DbClientAppSessionsView`); сеанс запроса отмечен текущим.
/// Браузер и ОС — из `User-Agent`. Аккаунт удалён — пустой список и пустой номер, как в Kotlin.
pub async fn sessions(
    account: &ClientAccountCtx,
    conn: &mut PgConnection,
    since: Timestamp,
) -> Result<ClientAppSessionsResponse, AppError> {
    type Row = (
        String,
        Option<ClientAppSessionId>,
        Option<String>,
        Option<String>,
        Option<jiff_sqlx::Timestamp>,
        Option<jiff_sqlx::Timestamp>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT acc.phone_digits, s.id, s.user_agent, s.ip, s.created_at, s.last_seen_at
         FROM client_app_accounts acc
         LEFT JOIN client_app_sessions s ON s.account_id = acc.id AND s.last_seen_at > $2
         WHERE acc.id = $1 AND acc.deleted_at IS NULL
         ORDER BY s.last_seen_at DESC, s.id",
    )
    .bind(account.account_id)
    .bind(since.to_sqlx())
    .fetch_all(conn)
    .await?;
    let phone = rows.first().map(|row| row.0.clone()).unwrap_or_default();
    let sessions = rows
        .into_iter()
        .filter_map(|(_, id, user_agent, ip, created_at, last_seen_at)| {
            let (id, created_at, last_seen_at) = (id?, created_at?, last_seen_at?);
            let device = user_agent_info(user_agent.as_deref().unwrap_or_default());
            Some(ClientAppSessionSchema {
                id,
                browser: device.browser,
                os: device.os.map(str::to_owned),
                platform: device.platform,
                ip,
                created_at: Instant(created_at.to_jiff()),
                last_seen_at: Instant(last_seen_at.to_jiff()),
                current: id == account.session_id,
            })
        })
        .collect();
    Ok(ClientAppSessionsResponse { sessions, phone })
}

#[cfg(test)]
mod tests;
