//! Тексты задач. Ошибки агрегата задач Kotlin пишет по-русски при любом языке, перевода нет; клиент другой
//! организации при создании — [`crate::clients::CLIENT_NOT_FOUND`] на языке запроса.

use crate::Text;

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
