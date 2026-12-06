//! Тексты раздела «Группы и расписание»: группы, расписание группы, период занятий, виджеты расписания.
//!
//! `Messages.GroupNotFound` — [`crate::clients::GROUP_NOT_FOUND`] (им же отвечают записи в группы).

use crate::{Lang, Text};

/// `Messages.GroupAlreadyExists`.
pub const GROUP_ALREADY_EXISTS: Text = Text {
    ru: "Группа с таким идентификатором уже существует",
    en: "Group with this ID already exists",
};

/// `Messages.GroupNameAlreadyExists`.
pub const GROUP_NAME_ALREADY_EXISTS: Text = Text {
    ru: "Группа с таким названием уже существует",
    en: "Group with this name already exists",
};

/// `Messages.ScheduleEffectiveFromInPast`.
pub const SCHEDULE_EFFECTIVE_FROM_IN_PAST: Text = Text {
    ru: "Расписание нельзя изменить задним числом",
    en: "Schedule cannot be changed retroactively",
};

/// `Messages.DuplicateScheduleSlot`: правило [day] [time] повторяется; [day] — имя дня (`MONDAY`), [time] —
/// время в записи Kotlin `LocalTime.toString()`.
pub fn duplicate_schedule_slot(lang: Lang, day: &str, time: &str) -> String {
    match lang {
        Lang::Ru => format!("Слот повторяется в расписании: {day} {time}"),
        Lang::En => format!("Duplicate schedule slot: {day} {time}"),
    }
}

/// `Messages.ScheduleEndBeforeStart`: окончание [end] не позже начала [start].
pub fn schedule_end_before_start(lang: Lang, start: &str, end: &str) -> String {
    match lang {
        Lang::Ru => format!("Время окончания должно быть позже времени начала: {start} – {end}"),
        Lang::En => format!("End time must be after start time: {start} – {end}"),
    }
}

/// `Messages.InvalidSchedulePeriod`.
pub const INVALID_SCHEDULE_PERIOD: Text = Text {
    ru: "Дата окончания периода не может быть раньше даты начала",
    en: "Period end date cannot precede its start date",
};

/// `Messages.SchedulePeriodTooLong`: период длиннее [days] дней.
pub fn schedule_period_too_long(lang: Lang, days: i32) -> String {
    match lang {
        Lang::Ru => format!("Период расписания не может превышать {days} дней"),
        Lang::En => format!("Schedule period cannot exceed {days} days"),
    }
}

/// `Messages.WidgetNotFound`.
pub const WIDGET_NOT_FOUND: Text = Text {
    ru: "Виджет не найден",
    en: "Widget not found",
};

/// `Messages.WidgetUnavailable` — неизвестный, выключенный или удалённый ключ публичного виджета.
pub const WIDGET_UNAVAILABLE: Text = Text {
    ru: "Расписание недоступно",
    en: "Schedule is unavailable",
};

/// `WidgetsAccessDenied` — нет права `CAN_MANAGE_WIDGETS` (`requireManageWidgets`).
pub const WIDGETS_ACCESS_DENIED: Text = Text {
    ru: "Недостаточно прав для управления виджетами",
    en: "You do not have permission to manage widgets",
};
