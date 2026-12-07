//! Карточка занятия — аналог `read/sessions/DbSessionDetailView`; выборка занятий планировщика незакрытых
//! журналов — `read/sessions/DueSession.kt`.
//!
//! Скоуп — организация и текущий филиал через группу занятия: занятие группы другого филиала не найдено
//! (в Kotlin — любое занятие организации, server-rs/README.md, раздел 4 часть b).

use api::generated::models::SessionDetailResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::SessionStatus;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, GroupId, HallId, OrgId, SessionId};
use athletica_core::journal_window;
use athletica_core::time::{LocalDate, LocalTime};
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;
use sqlx::types::Json;

/// Строка карточки занятия.
#[derive(sqlx::FromRow)]
struct SessionDetailRow {
    /// Группа занятия.
    group_id: GroupId,
    /// Название группы.
    group_name: String,
    /// Дата занятия.
    date: jiff_sqlx::Date,
    /// Начало.
    start_time: jiff_sqlx::Time,
    /// Окончание.
    end_time: jiff_sqlx::Time,
    /// Зал.
    hall_id: HallId,
    /// Статус.
    status: SessionStatus,
    /// Создано вне расписания.
    is_manual: bool,
    /// Перенесено.
    is_rescheduled: bool,
    /// Заметки.
    notes: Option<String>,
    /// Тренеры по идентификатору.
    employee_ids: Json<Vec<EmployeeId>>,
    /// Состав тренеров заменён на занятии.
    is_employee_assignment_overridden: bool,
}

/// Карточка занятия [id] текущего филиала организации [ctx]; `SESSION_NOT_FOUND`, если его нет.
pub async fn session_detail(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: SessionId,
) -> Result<SessionDetailResponse, AppError> {
    let row: Option<SessionDetailRow> = sqlx::query_as(
        "SELECT s.group_id, g.name AS group_name, s.date, s.start_time, s.end_time, s.hall_id, s.status,
                s.origin_slot_id IS NULL AS is_manual, s.is_rescheduled, s.notes,
                s.is_employee_assignment_overridden,
                COALESCE((SELECT jsonb_agg(se.employee_id ORDER BY se.employee_id)
                            FROM session_employees se WHERE se.session_id = s.id), '[]'::jsonb) AS employee_ids
           FROM sessions s
           JOIN groups g ON g.id = s.group_id AND g.org_id = s.org_id
          WHERE s.id = $1 AND s.org_id = $2 AND g.branch_id = $3",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_optional(conn)
    .await?;
    let row = athletica_core::ensure_some!(row, "SESSION_NOT_FOUND", "Занятие не найдено");
    Ok(SessionDetailResponse {
        id,
        group_id: row.group_id,
        group_name: row.group_name,
        date: LocalDate(row.date.to_jiff()),
        start_time: LocalTime(row.start_time.to_jiff()),
        end_time: LocalTime(row.end_time.to_jiff()),
        hall_id: row.hall_id,
        status: row.status,
        is_manual: row.is_manual,
        is_rescheduled: row.is_rescheduled,
        notes: row.notes,
        employee_ids: row.employee_ids.0,
        is_employee_assignment_overridden: row.is_employee_assignment_overridden,
    })
}

/// Запланированные занятия всех организаций от даты [from_date], срок задачи «Закрыть журнал» по которым
/// наступил к моменту [now] за последние [lookback] и задача ещё не резервировалась (`dueJournalSessions`): пары
/// организация — занятие по организации и сроку. Срок перепроверяет резервирование под блокировкой занятия.
pub async fn due_journal_sessions(
    conn: &mut PgConnection,
    now: Timestamp,
    from_date: Date,
    lookback: SignedDuration,
) -> Result<Vec<(OrgId, SessionId)>, AppError> {
    Ok(sqlx::query_as(&format!(
        "WITH candidates AS (
             SELECT s.id, s.org_id, {deadline} AS deadline
               FROM sessions s
               JOIN organizations o ON o.id = s.org_id
               LEFT JOIN attendance_control_settings acs ON acs.org_id = s.org_id
              WHERE s.status = 'scheduled'
                AND s.date >= $3
                AND s.date <= {latest}
                AND {enabled}
                AND NOT EXISTS (SELECT 1 FROM session_overdue_tasks t WHERE t.session_id = s.id)
         )
         SELECT org_id, id
           FROM candidates
          WHERE {due}
          ORDER BY org_id, deadline, id",
        deadline = journal_window::DEADLINE,
        latest = journal_window::latest_local_date("$1"),
        enabled = journal_window::ENABLED,
        due = journal_window::due("$1", "$2"),
    ))
    .bind(now.to_sqlx())
    .bind(lookback.as_secs_f64())
    .bind(from_date.to_sqlx())
    .fetch_all(conn)
    .await?)
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;
    use jiff::civil::{date, time};

    use super::*;
    use crate::testing::SessionFixture;

    #[tokio::test]
    async fn detail_shows_status_coaches_and_manual_flag() {
        let fixture = SessionFixture::new().await;
        let group = fixture.group("Утро", fixture.ctx.branch_id).await;
        let session = fixture
            .session(group, date(2026, 12, 7), time(10, 0, 0, 0))
            .await;
        let coach = fixture.employee("Тренер").await;
        sqlx::query("INSERT INTO session_employees (session_id, employee_id) VALUES ($1, $2)")
            .bind(session)
            .bind(coach)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE sessions SET status = 'cancelled', notes = 'Ремонт' WHERE id = $1")
            .bind(session)
            .execute(&fixture.db.pool)
            .await
            .unwrap();

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let detail = session_detail(&fixture.ctx, &mut conn, session)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&detail).unwrap(),
            serde_json::json!({
                "id": session, "groupId": group, "groupName": "Утро", "date": "2026-12-07",
                "startTime": "10:00", "endTime": "11:00", "hallId": fixture.hall, "status": "CANCELLED",
                "isManual": true, "isRescheduled": false, "notes": "Ремонт", "employeeIds": [coach],
                "isEmployeeAssignmentOverridden": false,
            })
        );
    }

    #[tokio::test]
    async fn session_of_other_branch_or_org_is_not_found() {
        let fixture = SessionFixture::new().await;
        let other_branch = fixture.branch("Север").await;
        let group = fixture.group("Север", other_branch).await;
        let session = fixture
            .session(group, date(2026, 12, 7), time(10, 0, 0, 0))
            .await;
        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let error = session_detail(&fixture.ctx, &mut conn, session)
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "SESSION_NOT_FOUND: Занятие не найдено");

        let stranger = TestDb::ctx(&fixture.db).await.unwrap();
        let stranger = EmployeeCtx {
            branch_id: other_branch,
            ..stranger
        };
        let error = session_detail(&stranger, &mut conn, session)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "SESSION_NOT_FOUND");
    }
}
