//! Главная страница — аналоги `read/home/DbTodayScheduleView` и `DbUnclosedSessionsView`.
//!
//! Скоуп — организация и текущий филиал через группу занятия. «Сегодня» и «сейчас» — параметры по `Clock`
//! (дата организации, момент), а не часы базы.

use api::generated::models::{
    TodaySessionItem, TodaySessionsResponse, UnclosedSessionItem, UnclosedSessionsResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::SessionId;
use athletica_core::time::{LocalDate, LocalTime};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Подпись зала, когда занятие не привязано к залу (`HALL_NOT_SET`).
const HALL_NOT_SET: &str = "Не указан";

/// Строка занятия главной.
#[derive(sqlx::FromRow)]
struct HomeSessionRow {
    /// Занятие.
    id: SessionId,
    /// Дата.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Название группы.
    group_name: Option<String>,
    /// Название зала.
    hall_name: Option<String>,
}

/// Запланированные занятия текущего филиала организации [ctx] на дату [date] по времени начала
/// (`DbTodayScheduleView.sessionsOn`); [date] — «сегодня» организации по `Clock`.
pub async fn today_sessions(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    date: Date,
) -> Result<TodaySessionsResponse, AppError> {
    let rows: Vec<HomeSessionRow> = sqlx::query_as(
        "SELECT s.id, s.date, s.start_time, s.end_time, g.name AS group_name, h.name AS hall_name
           FROM sessions s
           JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id AND g.branch_id = $2
           LEFT JOIN halls h ON h.id = s.hall_id
          WHERE s.org_id = $1 AND s.date = $3 AND s.status = 'scheduled'
          ORDER BY s.start_time, s.id",
    )
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .bind(date.to_sqlx())
    .fetch_all(conn)
    .await?;
    let sessions = rows
        .into_iter()
        .map(|row| TodaySessionItem {
            session_id: row.id,
            group_name: row.group_name.unwrap_or_default(),
            start_time: LocalTime(row.start_time.to_jiff()),
            end_time: LocalTime(row.end_time.to_jiff()),
            hall_name: row.hall_name.unwrap_or_else(|| HALL_NOT_SET.into()),
        })
        .collect();
    Ok(TodaySessionsResponse {
        date: LocalDate(date),
        sessions,
    })
}

/// Источник и условие незакрытых занятий: запланированные занятия филиала `$2` организации `$1`, которые по
/// расписанию закончились к моменту `$3` в поясе организации. Верхняя граница местной даты — дата `$3` в UTC
/// плюс сутки (`JournalWindowSql.LATEST_LOCAL_DATE`): сдвиг пояса не больше суток, будущие занятия отсекаются
/// по индексу.
const UNCLOSED_FROM: &str = "
      FROM sessions s
      JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id AND g.branch_id = $2
      JOIN organizations o ON o.id = s.org_id
      LEFT JOIN halls h ON h.id = s.hall_id
     WHERE s.org_id = $1
       AND s.status = 'scheduled'
       AND s.date <= (($3::timestamptz AT TIME ZONE 'UTC')::date + 1)
       AND (s.date + s.end_time) AT TIME ZONE o.timezone <= $3::timestamptz";

/// Незакрытые журналы для главной (`DbUnclosedSessionsView.unclosed`): занятия из [`UNCLOSED_FROM`] на момент
/// [now] от недавних к давним, не больше [limit] (нормализован маршрутом), и их общее число.
pub async fn unclosed_sessions(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    now: Timestamp,
    limit: i32,
) -> Result<UnclosedSessionsResponse, AppError> {
    let rows: Vec<HomeSessionRow> = sqlx::query_as(&format!(
        "SELECT s.id, s.date, s.start_time, s.end_time, g.name AS group_name, h.name AS hall_name
         {UNCLOSED_FROM}
         ORDER BY s.date DESC, s.end_time DESC, s.id
         LIMIT $4"
    ))
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .bind(now.to_sqlx())
    .bind(i64::from(limit))
    .fetch_all(&mut *conn)
    .await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) {UNCLOSED_FROM}"))
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .bind(now.to_sqlx())
        .fetch_one(conn)
        .await?;
    let sessions = rows
        .into_iter()
        .map(|row| UnclosedSessionItem {
            session_id: row.id,
            group_name: row.group_name.unwrap_or_default(),
            date: LocalDate(row.date.to_jiff()),
            start_time: LocalTime(row.start_time.to_jiff()),
            end_time: LocalTime(row.end_time.to_jiff()),
            hall_name: row.hall_name.unwrap_or_else(|| HALL_NOT_SET.into()),
        })
        .collect();
    Ok(UnclosedSessionsResponse {
        sessions,
        total: i32::try_from(total).unwrap_or(i32::MAX),
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};

    use super::*;
    use crate::testing::SessionFixture;

    #[tokio::test]
    async fn today_scheduled_sessions_of_branch_by_start_time() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let north = fixture.branch("Север").await;
        let foreign = fixture.group("Север", north).await;
        let day = date(2026, 12, 7);
        let late = fixture.session(group, day, time(18, 0, 0, 0)).await;
        let early = fixture.session(group, day, time(9, 30, 0, 0)).await;
        let cancelled = fixture.session(group, day, time(12, 0, 0, 0)).await;
        fixture.set_status(cancelled, "cancelled").await;
        fixture
            .session(group, date(2026, 12, 8), time(9, 0, 0, 0))
            .await;
        fixture.session(foreign, day, time(9, 0, 0, 0)).await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let response = today_sessions(&fixture.ctx, &mut conn, day).await.unwrap();
        assert_eq!(
            serde_json::to_value(&response).unwrap(),
            serde_json::json!({"date": "2026-12-07", "sessions": [
                {"sessionId": early, "groupName": "Утро", "startTime": "09:30", "endTime": "10:30", "hallName": "Большой"},
                {"sessionId": late, "groupName": "Утро", "startTime": "18:00", "endTime": "19:00", "hallName": "Большой"},
            ]})
        );
        let empty = today_sessions(&fixture.ctx, &mut conn, date(2026, 12, 9))
            .await
            .unwrap();
        assert!(empty.sessions.is_empty());
    }

    #[tokio::test]
    async fn unclosed_are_ended_scheduled_sessions_of_branch_in_org_time_zone() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let north = fixture.branch("Север").await;
        let foreign = fixture.group("Север", north).await;
        let day = date(2026, 12, 7);
        // 12:00 по Москве = 09:00 UTC: закончилось занятие 10:00–11:00, а 11:30–12:30 ещё идёт
        let now: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
        let ended = fixture.session(group, day, time(10, 0, 0, 0)).await;
        let yesterday = fixture
            .session(group, date(2026, 12, 6), time(10, 0, 0, 0))
            .await;
        fixture.session(group, day, time(11, 30, 0, 0)).await;
        let completed = fixture
            .session(group, date(2026, 12, 5), time(10, 0, 0, 0))
            .await;
        fixture.set_status(completed, "completed").await;
        fixture.session(foreign, day, time(10, 0, 0, 0)).await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let response = unclosed_sessions(&fixture.ctx, &mut conn, now, 10)
            .await
            .unwrap();
        let ids: Vec<SessionId> = response.sessions.iter().map(|it| it.session_id).collect();
        assert_eq!((ids, response.total), (vec![ended, yesterday], 2));

        let limited = unclosed_sessions(&fixture.ctx, &mut conn, now, 1)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&limited).unwrap(),
            serde_json::json!({"sessions": [{
                "sessionId": ended, "groupName": "Утро", "date": "2026-12-07",
                "startTime": "10:00", "endTime": "11:00", "hallName": "Большой",
            }], "total": 2})
        );
    }
}
