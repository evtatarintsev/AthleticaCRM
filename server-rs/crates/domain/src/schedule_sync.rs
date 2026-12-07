//! Сверка расписания и занятий — аналог `domain/sessions/ScheduleSync.kt`, `DbScheduleSync.kt` и
//! `UntouchedSessions.kt`.
//!
//! Приводит занятия организации в соответствие с действующими версиями слотов в пределах горизонта
//! материализации. Горизонт — свойство системы, а не параметр вызова. Занятия, которых касался человек
//! ([`untouched`]), сверка не трогает никогда. Остальной домен занятий — `crate::sessions`.

use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use jiff::ToSpan;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Горизонт материализации занятий в месяцах от сегодняшнего дня.
const HORIZON_MONTHS: i32 = 3;

/// SQL-предикат «занятие не тронуто человеком» для таблицы `sessions` под псевдонимом [alias] —
/// единственное определение (`UntouchedSessions.predicate`): любой след человеческого решения — отмена,
/// завершение, перенос, свой состав тренеров, заметка, отметка посещения — выводит занятие из-под сверки.
pub fn untouched(alias: &str) -> String {
    format!(
        "{alias}.origin_slot_id IS NOT NULL
        AND {alias}.status = 'scheduled'
        AND {alias}.is_rescheduled = false
        AND {alias}.is_employee_assignment_overridden = false
        AND {alias}.notes IS NULL
        AND NOT EXISTS (SELECT 1 FROM session_attendance sa WHERE sa.session_id = {alias}.id)"
    )
}

/// Приводит занятия организации [org_id] в соответствие с расписанием на дату [today] организации — четыре
/// множественные операции SQL, как `DbScheduleSync.sync`.
pub async fn sync(org_id: OrgId, tx: &mut PgConnection, today: Date) -> Result<(), AppError> {
    let horizon = today
        .checked_add(HORIZON_MONTHS.months())
        .map_err(|err| AppError::Internal(err.into()))?;
    create_missing(org_id, tx, today, horizon).await?;
    let untouched = untouched("s");
    let update = format!(
        "UPDATE sessions s
            SET start_time = ss.start_time, end_time = ss.end_time, hall_id = ss.hall_id
           FROM schedule_slots ss
          WHERE s.origin_slot_id = ss.id AND s.org_id = $1 AND s.date >= $2
            AND {untouched}
            AND (s.start_time, s.end_time, s.hall_id)
                IS DISTINCT FROM (ss.start_time, ss.end_time, ss.hall_id)"
    );
    let delete_out_of_validity = format!(
        "DELETE FROM sessions s
          USING schedule_slots ss
          WHERE s.origin_slot_id = ss.id AND s.org_id = $1 AND s.date >= $2
            AND {untouched}
            AND NOT (ss.validity @> s.origin_date)"
    );
    let delete_employees = format!(
        "DELETE FROM session_employees se
          USING sessions s
          WHERE se.session_id = s.id AND s.org_id = $1 AND s.date >= $2
            AND {untouched}
            AND NOT EXISTS (SELECT 1 FROM group_employees ge
                             WHERE ge.group_id = s.group_id AND ge.employee_id = se.employee_id)"
    );
    let insert_employees = format!(
        "INSERT INTO session_employees (session_id, employee_id)
         SELECT s.id, ge.employee_id
           FROM sessions s
           JOIN group_employees ge ON ge.group_id = s.group_id
          WHERE s.org_id = $1 AND s.date >= $2
            AND {untouched}
             ON CONFLICT DO NOTHING"
    );
    for sql in [
        update,
        delete_out_of_validity,
        delete_employees,
        insert_employees,
    ] {
        sqlx::query(&sql)
            .bind(org_id)
            .bind(today.to_sqlx())
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

/// Организации, у которых есть группы, по возрастанию идентификатора — их обходит ежедневная сверка
/// (`syncAllSchedules`).
pub async fn orgs_with_groups(conn: &mut PgConnection) -> Result<Vec<OrgId>, AppError> {
    Ok(
        sqlx::query_scalar("SELECT DISTINCT org_id FROM groups ORDER BY org_id")
            .fetch_all(conn)
            .await?,
    )
}

/// Создаёт занятия на все подходящие даты периодов слотов внутри окна [today]..[horizon].
async fn create_missing(
    org_id: OrgId,
    tx: &mut PgConnection,
    today: Date,
    horizon: Date,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id,
                               origin_slot_id, origin_date)
         SELECT uuidv7(), ss.org_id, ss.group_id, d::date, ss.start_time, ss.end_time, ss.hall_id,
                ss.id, d::date
           FROM schedule_slots ss
           CROSS JOIN LATERAL generate_series(
                 GREATEST($2::date, lower(ss.validity)),
                 LEAST($3::date, COALESCE(upper(ss.validity) - 1, $3::date)),
                 interval '1 day') AS d
          WHERE ss.org_id = $1
            AND isodow_of(ss.day_of_week) = extract(isodow FROM d)
             ON CONFLICT (origin_slot_id, origin_date) DO NOTHING",
    )
    .bind(org_id)
    .bind(today.to_sqlx())
    .bind(horizon.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}
