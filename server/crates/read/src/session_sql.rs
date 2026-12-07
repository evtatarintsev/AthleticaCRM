//! SQL-фрагменты по занятию `s`, общие для проекций разных разделов (`read/SessionSql.kt`): занятия группы,
//! расписание, а дальше — публичное расписание и кабинет.

/// Тренеры занятия `s` с учётом замены состава на занятии, по имени — JSON-массив в форме
/// `ScheduleCoachSchema` (`SessionSql.COACHES_JSON`).
pub(crate) const COACHES_JSON: &str = "
    (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', e.id, 'name', e.name) ORDER BY e.name, e.id), '[]'::jsonb)
       FROM session_employees se
       JOIN employees e ON e.id = se.employee_id
      WHERE se.session_id = s.id)";

/// Состав тренеров занятия `s` изменён вручную на самом занятии (`SessionSql.COACHES_OVERRIDDEN`).
pub(crate) const COACHES_OVERRIDDEN: &str = "s.is_employee_assignment_overridden";

/// Дата, предписанная расписанием занятию `s`, если оно перенесено на другой день; иначе `NULL`
/// (`SessionSql.RESCHEDULED_FROM`).
pub(crate) const RESCHEDULED_FROM: &str =
    "CASE WHEN s.is_rescheduled AND s.origin_date <> s.date THEN s.origin_date END";

/// Занятие `s` создано вручную, вне расписания группы (`SessionSql.IS_MANUAL`).
pub(crate) const IS_MANUAL: &str = "s.origin_slot_id IS NULL";
