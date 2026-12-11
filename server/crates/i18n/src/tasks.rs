//! Тексты задач. Ошибки агрегата задач Kotlin пишет по-русски при любом языке, перевода нет; клиент другой
//! организации при создании — [`crate::clients::CLIENT_NOT_FOUND`] на языке запроса.

use crate::{Lang, Text};

/// `TASK_NOT_FOUND` из `DbTasks` и карточки задачи.
pub const TASK_NOT_FOUND: Text = Text {
    ru: "Задача не найдена",
    en: "Задача не найдена",
};

/// `TASK_ALREADY_EXISTS` из `DbTasks.new`.
pub const TASK_ALREADY_EXISTS: Text = Text {
    ru: "Задача с таким идентификатором уже существует",
    en: "Задача с таким идентификатором уже существует",
};

/// Календарный срок системной задачи выходит за пределы представимых дат.
pub const TASK_DUE_DATE_OUT_OF_RANGE: Text = Text {
    ru: "Срок задачи выходит за допустимые пределы",
    en: "The task due date is out of range",
};

/// `CLIENT_NOT_FOUND` из `DbTask.save`.
pub const TASK_CLIENT_NOT_FOUND: Text = Text {
    ru: "Клиент не найден",
    en: "Клиент не найден",
};

/// `UPLOAD_NOT_FOUND` из `DbTask.save`.
pub const TASK_UPLOAD_NOT_FOUND: Text = Text {
    ru: "Файл не найден",
    en: "Файл не найден",
};

/// `PERMISSION_DENIED` из `DbTask.requireEditable`: нет прав на задачу [id].
pub fn task_permission_denied(id: impl std::fmt::Display) -> String {
    format!("Нет прав для редактирования задачи {id}")
}

/// `TASK_ALREADY_ASSIGNED` из `DbTask.save`: задачу [id] успели взять.
pub fn task_already_assigned(id: impl std::fmt::Display) -> String {
    format!("Задача {id} уже назначена другому сотруднику")
}

/// `Messages.CheckClientTaskTitle`: задача после активации абонемента без участия сотрудника.
pub const CHECK_CLIENT_TASK_TITLE: Text = Text {
    ru: "Проверить клиента",
    en: "Check the client",
};

/// `Messages.CheckClientTaskDescription`: абонемент [membership] активирован системой, долгов в его группах —
/// [count].
pub fn check_client_task_description(lang: Lang, membership: &str, count: usize) -> String {
    match lang {
        Lang::Ru => format!(
            "Абонемент «{membership}» активирован без участия сотрудника. Неоплаченных занятий в группах абонемента: {count}. Погасите долг с абонемента или свяжитесь с клиентом."
        ),
        Lang::En => format!(
            "Membership “{membership}” was activated automatically. Unpaid sessions in its groups: {count}. Repay the debt from the membership or contact the client."
        ),
    }
}

/// `Messages.OverdueJournalTaskTitle`: закрыть журнал занятия группы [group].
pub fn overdue_journal_task_title(lang: Lang, group: &str) -> String {
    match lang {
        Lang::Ru => format!("Закрыть журнал: {group}"),
        Lang::En => format!("Close the journal: {group}"),
    }
}

/// `Messages.OverdueJournalTaskDescription`: занятие группы [group] в [time] прошло, журнал не закрыт.
pub fn overdue_journal_task_description(lang: Lang, group: &str, time: &str) -> String {
    match lang {
        Lang::Ru => format!(
            "Занятие группы «{group}» {time} прошло, но журнал посещаемости не закрыт. Отметьте посещаемость и проведите занятие."
        ),
        Lang::En => format!(
            "The “{group}” session on {time} is over, but its attendance journal is not closed. Mark attendance and complete the session."
        ),
    }
}
