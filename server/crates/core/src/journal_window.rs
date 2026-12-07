//! Правило срока закрытия журнала занятия — аналог `storage/sql/JournalWindowSql.kt`: выражения над `sessions s`,
//! `organizations o` и `attendance_control_settings acs`. Одно место для выборки занятий планировщика
//! (`read::sessions::due_journal_sessions`) и резервирования задачи по незакрытому журналу
//! (`domain::attendance_control::reserve_overdue_journal_task`). Значения по умолчанию подставлены литералами, а
//! не привязаны параметрами, как в Kotlin: они константы.

/// Срок закрытия журнала: конец занятия в часовом поясе организации плюс окно; не настроено — 120 минут
/// (`JournalWindowSql.DEFAULT_DELAY_MINUTES`, `domain::org::JournalCloseDelay::DEFAULT`).
pub const DEADLINE: &str = "((s.date + s.end_time) AT TIME ZONE o.timezone) \
     + make_interval(mins => COALESCE(acs.overdue_task_delay_minutes, 120))";

/// Включено ли создание задач по незакрытому журналу; не настроено — включено.
pub const ENABLED: &str = "COALESCE(acs.overdue_task_enabled, true)";

/// Верхняя граница местной даты занятия, которое уже могло закончиться к моменту [now] (SQL-выражение
/// `timestamptz`) в любом часовом поясе: сдвиг от UTC не больше суток. Отсекает по индексу будущие занятия.
pub fn latest_local_date(now: &str) -> String {
    format!("(({now}::timestamptz AT TIME ZONE 'UTC')::date + 1)")
}

/// Срок `deadline` наступил в окне `(now - lookback_seconds, now]`; аргументы — SQL-выражения момента [now] и
/// глубины просмотра в секундах [lookback_seconds].
pub fn due(now: &str, lookback_seconds: &str) -> String {
    format!(
        "deadline <= {now}::timestamptz \
         AND deadline > {now}::timestamptz - make_interval(secs => {lookback_seconds})"
    )
}
