//! Тексты каталога, проверки графов и подготовки шагов бизнес-процессов.

use crate::{Lang, Text};

/// Возвращает пользовательское пояснение сохранённого кода ошибки исполнителя.
pub fn execution_error(code: &str) -> Option<Text> {
    Some(match code {
        "BUSINESS_PROCESS_EMAIL_SEND_FAILED" => EMAIL_SEND_FAILED,
        "INTERNAL_ERROR" => EXECUTION_TECHNICAL_FAILURE,
        "BUSINESS_PROCESS_DEFINITION" => EXECUTION_DEFINITION_INVALID,
        "BUSINESS_PROCESS_SOURCE_EVENT" => EXECUTION_SOURCE_EVENT_INVALID,
        "BUSINESS_PROCESS_CONDITION" => COMPARISON_INCOMPATIBLE,
        "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE" => EMPLOYEE_RECIPIENT_UNAVAILABLE,
        "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE" => {
            crate::notifications::BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE
        }
        "BUSINESS_PROCESS_EMAIL_ADDRESS" => EMAIL_ADDRESS_UNAVAILABLE,
        "BUSINESS_PROCESS_EMAIL_SUBJECT" => EMAIL_SUBJECT_INVALID,
        "MEMBERSHIP_NOT_FOUND" => crate::memberships::MEMBERSHIP_NOT_FOUND,
        "MEMBERSHIP_NOT_ACTIVE" => crate::memberships::MEMBERSHIP_NOT_ACTIVE,
        "MEMBERSHIP_FINAL" => crate::memberships::MEMBERSHIP_FINAL,
        "MEMBERSHIP_CHANGED_CONCURRENTLY" => crate::memberships::MEMBERSHIP_CHANGED_CONCURRENTLY,
        "MEMBERSHIP_FROZEN" => crate::memberships::MEMBERSHIP_EXTENSION_FROZEN,
        "EXTENSION_DATE_OUT_OF_RANGE" => crate::memberships::MEMBERSHIP_EXTENSION_DATE_OUT_OF_RANGE,
        "EXTENSION_REASON_REQUIRED" => crate::memberships::MEMBERSHIP_EXTENSION_REASON_REQUIRED,
        "EXTENSION_NOT_LATER" => crate::memberships::MEMBERSHIP_EXTENSION_NOT_LATER,
        "CLIENT_NOT_FOUND" => crate::clients::CLIENT_NOT_FOUND,
        "NAME_REQUIRED" => EXECUTION_TASK_TITLE_REQUIRED,
        "TASK_DUE_DATE_OUT_OF_RANGE" => crate::tasks::TASK_DUE_DATE_OUT_OF_RANGE,
        "TASK_ALREADY_EXISTS" => crate::tasks::TASK_ALREADY_EXISTS,
        "ORG_NOT_FOUND" => crate::org::ORG_NOT_FOUND,
        _ => return None,
    })
}

/// У сотрудника нет права управлять бизнес-процессами.
pub const MANAGE_ACCESS_DENIED: Text = Text {
    ru: "Нет права управлять бизнес-процессами",
    en: "You do not have permission to manage business processes",
};

/// Процесс с этим идентификатором отсутствует в организации.
pub const PROCESS_NOT_FOUND: Text = Text {
    ru: "Бизнес-процесс не найден",
    en: "Business process not found",
};

/// Черновик уже изменился после получения текущей копии.
pub const DRAFT_REVISION_CONFLICT: Text = Text {
    ru: "Черновик уже изменён. Загрузите текущую редакцию",
    en: "The draft has changed. Load the current revision",
};

/// Активное назначение изменилось после получения текущего состояния.
pub const BINDING_REVISION_CONFLICT: Text = Text {
    ru: "Назначение бизнес-процесса изменилось. Загрузите текущее состояние",
    en: "The business process binding has changed. Load the current state",
};

/// Указанный процесс сейчас не назначен на своё событие.
pub const PROCESS_NOT_ACTIVE: Text = Text {
    ru: "Этот бизнес-процесс сейчас не активен",
    en: "This business process is not active",
};

/// Событие черновика не совпадает с событием процесса.
pub const DRAFT_EVENT_MISMATCH: Text = Text {
    ru: "Нельзя изменить событие бизнес-процесса",
    en: "The business process event cannot be changed",
};

/// Максимальное число сохранённых позиций на канве.
pub fn layout_position_limit(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("На канве можно сохранить не более {max} позиций узлов"),
        Lang::En => format!("The layout can contain at most {max} node positions"),
    }
}

/// Расположение узлов или камеры содержит недопустимое число.
pub const DRAFT_LAYOUT_INVALID: Text = Text {
    ru: "Расположение узлов и камеры должно содержать конечные числа",
    en: "Node positions and the viewport must contain finite numbers",
};

/// Название содержит нулевой символ, который нельзя записать в БД.
pub const PROCESS_NAME_INVALID: Text = Text {
    ru: "Название бизнес-процесса содержит недопустимый символ U+0000",
    en: "The business process name contains the invalid character U+0000",
};

/// В настройке указан сотрудник, которого нет в организации.
pub fn draft_employee_not_found(lang: Lang, field: &str) -> String {
    match lang {
        Lang::Ru => format!("Сотрудник в поле {field} не найден в организации"),
        Lang::En => format!("The employee in the {field} field was not found in the organization"),
    }
}

/// Сообщение с идентификатором проблемного узла.
pub fn node_message(lang: Lang, id: impl std::fmt::Display, message: &str) -> String {
    match lang {
        Lang::Ru => format!("Узел {id}. {message}"),
        Lang::En => format!("Node {id}. {message}"),
    }
}

/// Превышено допустимое число узлов графа.
pub fn node_limit(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("В схеме может быть не больше {max} узлов"),
        Lang::En => format!("The process can contain at most {max} nodes"),
    }
}

/// Определение графа превышает допустимый размер.
pub const DEFINITION_SIZE_LIMIT: Text = Text {
    ru: "Размер определения бизнес-процесса превышает 256 КиБ",
    en: "The business process definition exceeds 256 KiB",
};

/// Текстовое поле превышает допустимую длину.
pub fn text_limit(lang: Lang, field: &str, max: usize) -> String {
    match lang {
        Lang::Ru => format!("Поле {field} может содержать не больше {max} символов"),
        Lang::En => format!("The {field} field can contain at most {max} characters"),
    }
}

/// Текстовое поле содержит нулевой символ, который нельзя записать в JSONB.
pub fn text_contains_nul(lang: Lang, field: &str) -> String {
    match lang {
        Lang::Ru => format!("Поле {field} содержит недопустимый символ U+0000"),
        Lang::En => format!("The {field} field contains the invalid character U+0000"),
    }
}

/// В схеме повторяется идентификатор узла.
pub const DUPLICATE_NODE: Text = Text {
    ru: "Идентификатор узла повторяется",
    en: "The node ID is duplicated",
};

/// В схеме есть больше одного начального узла.
pub const MULTIPLE_START_NODES: Text = Text {
    ru: "Допускается только один начальный узел",
    en: "Only one start node is allowed",
};

/// В схеме нет начального узла.
pub const START_NODE_REQUIRED: Text = Text {
    ru: "В схеме нужен начальный узел",
    en: "The process requires a start node",
};

/// Ссылка на начало указывает на другой узел.
pub const START_NODE_MISMATCH: Text = Text {
    ru: "startNodeId должен указывать на начальный узел",
    en: "startNodeId must refer to the start node",
};

/// Ссылка на начало не указана.
pub const START_NODE_ID_REQUIRED: Text = Text {
    ru: "Начальный узел не указан в startNodeId",
    en: "Set startNodeId to the start node",
};

/// Превышена допустимая глубина условий.
pub fn condition_depth_limit(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("Глубина условия не может превышать {max}"),
        Lang::En => format!("Condition depth cannot exceed {max}"),
    }
}

/// Превышено допустимое число сравнений в графе.
pub fn comparison_limit(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("В схеме может быть не больше {max} сравнений"),
        Lang::En => format!("The process can contain at most {max} comparisons"),
    }
}

/// Группа условий пуста.
pub const CONDITION_GROUP_EMPTY: Text = Text {
    ru: "В группе условий нужно хотя бы одно условие",
    en: "A condition group must contain at least one condition",
};

/// Переход на начальный узел запрещён.
pub const TRANSITION_TO_START: Text = Text {
    ru: "В начальный узел нельзя провести переход",
    en: "A transition cannot lead to the start node",
};

/// Узел, на который ссылается переход, отсутствует в схеме.
pub fn transition_target_missing(lang: Lang, target: impl std::fmt::Display) -> String {
    match lang {
        Lang::Ru => format!("Узел перехода {target} не существует"),
        Lang::En => format!("The transition target {target} does not exist"),
    }
}

/// Узел недостижим из начала.
pub const NODE_UNREACHABLE: Text = Text {
    ru: "Узел недостижим из начала",
    en: "The node is unreachable from the start node",
};

/// Узел входит в цикл.
pub const NODE_IN_CYCLE: Text = Text {
    ru: "Узел входит в цикл",
    en: "The node is part of a cycle",
};

/// Обязательное поле узла не заполнено.
pub fn field_required(lang: Lang, field: &str) -> String {
    match lang {
        Lang::Ru => format!("Заполните поле {field}"),
        Lang::En => format!("Fill in the {field} field"),
    }
}

/// Сравнение невозможно применить к зарегистрированному полю.
pub const COMPARISON_INCOMPATIBLE: Text = Text {
    ru: "Поле, оператор и значение сравнения несовместимы",
    en: "The comparison field, operator, and value are incompatible",
};

/// Опубликованная версия содержит неподдерживаемый формат или узел.
pub const EXECUTION_DEFINITION_INVALID: Text = Text {
    ru: "Не удалось выполнить узел опубликованной версии",
    en: "Could not execute a node in the published version",
};

/// Событие не содержит корректных данных для выполнения процесса.
pub const EXECUTION_SOURCE_EVENT_INVALID: Text = Text {
    ru: "Некорректное событие запуска",
    en: "The event that triggered the run is invalid",
};

/// Безопасное описание технической ошибки шага для истории.
pub const EXECUTION_TECHNICAL_FAILURE: Text = Text {
    ru: "Технический сбой при выполнении шага",
    en: "A technical error occurred while executing the step",
};

/// Запрос повтора ссылается на отказ, который уже не является текущим.
pub const EXECUTION_FAILURE_CHANGED: Text = Text {
    ru: "Отказ уже изменился. Обновите карточку запуска",
    en: "The failure has changed. Refresh the run details",
};

/// Заголовок задачи после подстановок оказался пустым.
pub const EXECUTION_TASK_TITLE_REQUIRED: Text = Text {
    ru: "Заполните заголовок задачи",
    en: "Fill in the task title",
};

/// У получателя отсутствует пригодный адрес электронной почты.
pub const EMAIL_ADDRESS_UNAVAILABLE: Text = Text {
    ru: "У получателя нет пригодного email",
    en: "The recipient has no valid email address",
};

/// Тема письма содержит символ, недопустимый в почтовом заголовке.
pub const EMAIL_SUBJECT_INVALID: Text = Text {
    ru: "Тема письма содержит недопустимый символ",
    en: "The email subject contains an invalid character",
};

/// Почтовая очередь исчерпала попытки отправки.
pub const EMAIL_SEND_FAILED: Text = Text {
    ru: "Не удалось отправить письмо после пяти попыток",
    en: "The email could not be sent after five attempts",
};

/// Получатель отсутствует или не может работать в системе организации.
pub const EMPLOYEE_RECIPIENT_UNAVAILABLE: Text = Text {
    ru: "Сотрудник-получатель недоступен",
    en: "The employee recipient is unavailable",
};

/// Подстановка вместо числового остатка безлимитного абонемента.
pub const UNLIMITED_SESSIONS: Text = Text {
    ru: "Безлимит",
    en: "Unlimited",
};

/// Ключ шаблона отсутствует в каталоге.
pub const TEMPLATE_NOT_FOUND: Text = Text {
    ru: "Шаблон бизнес-процесса не найден",
    en: "Business process template not found",
};

/// Название шаблона ручной проверки остатка.
pub const TEMPLATE_REVIEW_NAME: Text = Text {
    ru: "Ручная проверка остатка",
    en: "Review remaining sessions",
};

/// Описание шаблона ручной проверки остатка.
pub const TEMPLATE_REVIEW_DESCRIPTION: Text = Text {
    ru: "Закрывает истёкший абонемент без остатка. Если остались занятия или абонемент безлимитный, создаёт задачу без исполнителя.",
    en: "Closes expired memberships with no remaining sessions. Creates an unassigned task when sessions remain or the membership is unlimited.",
};

/// Название шаблона закрытия.
pub const TEMPLATE_CLOSE_NAME: Text = Text {
    ru: "Закрытие истёкшего абонемента",
    en: "Close expired membership",
};

/// Описание шаблона закрытия.
pub const TEMPLATE_CLOSE_DESCRIPTION: Text = Text {
    ru: "Закрывает истёкший абонемент независимо от остатка занятий.",
    en: "Closes expired memberships regardless of the remaining sessions.",
};

/// Название шаблона продления.
pub const TEMPLATE_EXTEND_NAME: Text = Text {
    ru: "Продление с уведомлением",
    en: "Extend and notify",
};

/// Описание шаблона продления.
pub const TEMPLATE_EXTEND_DESCRIPTION: Text = Text {
    ru: "Прибавляет 7 дней к дате окончания и уведомляет сотрудника, выдавшего абонемент, если у него есть доступ.",
    en: "Adds 7 days to the end date and notifies the employee who issued the membership if they have access.",
};

/// Заголовок задачи ручной проверки.
pub const TEMPLATE_REVIEW_TASK_TITLE: Text = Text {
    ru: "Проверить остаток по истёкшему абонементу",
    en: "Review remaining sessions on an expired membership",
};

/// Начало строки с названием абонемента в задаче.
pub const TEMPLATE_REVIEW_TASK_MEMBERSHIP: Text = Text {
    ru: "Абонемент: ",
    en: "Membership: ",
};

/// Начало строки с датой окончания абонемента в задаче.
pub const TEMPLATE_REVIEW_TASK_END_DATE: Text = Text {
    ru: "\nДата окончания: ",
    en: "\nEnd date: ",
};

/// Причина автоматического продления.
pub const TEMPLATE_EXTEND_REASON: Text = Text {
    ru: "Продление при истечении срока абонемента",
    en: "Extension when the membership expires",
};

/// Заголовок уведомления о продлении.
pub const TEMPLATE_EXTEND_NOTIFICATION_TITLE: Text = Text {
    ru: "Абонемент продлён",
    en: "Membership extended",
};

/// Текст перед новой датой окончания.
pub const TEMPLATE_EXTEND_NOTIFICATION_END_DATE: Text = Text {
    ru: " действует до ",
    en: " is valid until ",
};

/// Узел отсутствует в реестре возможностей события.
pub const UNSUPPORTED_NODE: Text = Text {
    ru: "Этот блок недоступен для выбранного события",
    en: "This block is unavailable for the selected event",
};

/// Вариант получателя отсутствует в реестре возможностей события.
pub const UNSUPPORTED_RECIPIENT: Text = Text {
    ru: "Этот вариант получателя недоступен для выбранного события",
    en: "This recipient option is unavailable for the selected event",
};

/// Подстановка отсутствует в реестре возможностей события.
pub const UNSUPPORTED_TEXT_FIELD: Text = Text {
    ru: "Эта подстановка недоступна для выбранного события",
    en: "This placeholder is unavailable for the selected event",
};

/// Поле сравнения отсутствует в реестре возможностей события.
pub const UNSUPPORTED_COMPARISON_FIELD: Text = Text {
    ru: "Это поле сравнения недоступно для выбранного события",
    en: "This comparison field is unavailable for the selected event",
};
