//! Задача по незакрытому журналу — аналог `domain/attendancecontrol/OverdueJournalTask.kt`: занятие занимается в
//! `session_overdue_tasks` под блокировкой, поэтому по занятию бывает не больше одной задачи при повторных и
//! параллельных проходах планировщика. Настройки контроля посещаемости — `crate::org`.

use athletica_core::auth::SystemCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{SessionId, TaskId};
use athletica_core::journal_window;
use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Занятие, по которому зарезервирована задача «Закрыть журнал».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdueJournalTask {
    /// Дата занятия.
    pub date: Date,
    /// Начало по расписанию.
    pub start_time: Time,
    /// Окончание по расписанию.
    pub end_time: Time,
    /// Название группы.
    pub group_name: String,
}

/// Блокирует запланированное занятие [session_id] организации [ctx], перепроверяет на момент [now], что срок задачи
/// наступил за последние [lookback] и задачи включены, и резервирует за занятием задачу [task_id]
/// (`reserveOverdueJournalTask`). `None` — срок не наступил, занятие не запланировано или задача уже
/// резервировалась.
pub async fn reserve_overdue_journal_task(
    ctx: &SystemCtx,
    tx: &mut PgConnection,
    session_id: SessionId,
    task_id: TaskId,
    now: Timestamp,
    lookback: SignedDuration,
) -> Result<Option<OverdueJournalTask>, AppError> {
    let row: Option<(jiff_sqlx::Date, jiff_sqlx::Time, jiff_sqlx::Time, String)> =
        sqlx::query_as(&format!(
            "WITH locked AS MATERIALIZED (
                 SELECT id, org_id, group_id, date, start_time, end_time
                   FROM sessions
                  WHERE id = $1 AND org_id = $2 AND status = 'scheduled'
                    FOR UPDATE
             ), candidate AS (
                 SELECT s.*, g.name AS group_name, {deadline} AS deadline
                   FROM locked s
                   JOIN organizations o ON o.id = s.org_id
                   JOIN groups g ON g.id = s.group_id
                   LEFT JOIN attendance_control_settings acs ON acs.org_id = s.org_id
                  WHERE {enabled}
             ), reserved AS (
                 INSERT INTO session_overdue_tasks (session_id, org_id, task_id)
                 SELECT id, org_id, $3 FROM candidate WHERE {due}
                     ON CONFLICT (session_id) DO NOTHING
                 RETURNING session_id
             )
             SELECT c.date, c.start_time, c.end_time, c.group_name
               FROM candidate c JOIN reserved r ON r.session_id = c.id",
            deadline = journal_window::DEADLINE,
            enabled = journal_window::ENABLED,
            due = journal_window::due("$4", "$5"),
        ))
        .bind(session_id)
        .bind(ctx.org_id)
        .bind(task_id)
        .bind(now.to_sqlx())
        .bind(lookback.as_secs_f64())
        .fetch_optional(tx)
        .await?;
    Ok(row.map(
        |(date, start_time, end_time, group_name)| OverdueJournalTask {
            date: date.to_jiff(),
            start_time: start_time.to_jiff(),
            end_time: end_time.to_jiff(),
            group_name,
        },
    ))
}
