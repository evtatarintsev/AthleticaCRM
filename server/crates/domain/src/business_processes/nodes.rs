//! Предметные узлы, настройка получателей и текстовые подстановки.

use athletica_core::ids::{BusinessProcessNodeId, EmployeeId};
use athletica_core::values::PositiveInt;
use serde::{Deserialize, Deserializer};

use super::conditions::{Comparison, Condition, DraftComparison};

object_model! {
    "DraftNode", [tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields],
    /// Узел черновика. Отсутствие настройки сохраняет незавершённое редактирование.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DraftNode {
        /// Начало по событию.
        Start {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Следующий узел, если соединение задано.
            next: Option<BusinessProcessNodeId>,
        },
        /// Шлюз с двумя альтернативами.
        Condition {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Редактируемое условие.
            condition: Option<Condition<DraftComparison>>,
            /// Переход при выполненном условии.
            on_true: Option<BusinessProcessNodeId>,
            /// Переход при невыполненном условии.
            on_false: Option<BusinessProcessNodeId>,
        },
        /// Закрытие абонемента.
        MembershipClose {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Следующий узел.
            next: Option<BusinessProcessNodeId>,
        },
        /// Продление абонемента.
        MembershipExtend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Число дней для прибавления к дате окончания.
            days: Option<PositiveInt>,
            /// Причина продления.
            reason: Option<Vec<TextFragment>>,
            /// Следующий узел.
            next: Option<BusinessProcessNodeId>,
        },
        /// Создание системной задачи.
        TaskCreate {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Заголовок задачи.
            title: Option<Vec<TextFragment>>,
            /// Описание задачи.
            description: Option<Vec<TextFragment>>,
            /// Срок в календарных днях от выполнения.
            due_in_days: Option<u32>,
            /// Настройка исполнителя.
            assignee: Option<TaskAssignee<Option<EmployeeId>>>,
            /// Следующий узел.
            next: Option<BusinessProcessNodeId>,
        },
        /// Отправка внутреннего уведомления.
        NotificationSend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Настройка получателя.
            recipient: Option<NotificationRecipient<Option<EmployeeId>>>,
            /// Заголовок уведомления.
            title: Option<Vec<TextFragment>>,
            /// Текст уведомления.
            text: Option<Vec<TextFragment>>,
            /// Следующий узел.
            next: Option<BusinessProcessNodeId>,
        },
        /// Отправка email.
        EmailSend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Настройка получателя.
            recipient: Option<EmailRecipient<Option<EmployeeId>>>,
            /// Тема письма.
            subject: Option<Vec<TextFragment>>,
            /// Текст письма.
            text: Option<Vec<TextFragment>>,
            /// Следующий узел.
            next: Option<BusinessProcessNodeId>,
        },
        /// Завершение процесса.
        End {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
        },
    }
}

impl DraftNode {
    /// Устойчивый идентификатор узла.
    pub fn id(&self) -> BusinessProcessNodeId {
        match self {
            Self::Start { id, .. }
            | Self::Condition { id, .. }
            | Self::MembershipClose { id, .. }
            | Self::MembershipExtend { id, .. }
            | Self::TaskCreate { id, .. }
            | Self::NotificationSend { id, .. }
            | Self::EmailSend { id, .. }
            | Self::End { id } => *id,
        }
    }
}

object_model! {
    "PublishedNode", [tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields],
    /// Узел опубликованного графа со всеми обязательными настройками и переходами.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PublishedNode {
        /// Начало по событию.
        Start {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Шлюз с двумя альтернативами.
        Condition {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Настроенное условие.
            condition: Condition<Comparison>,
            /// Переход при выполненном условии.
            on_true: BusinessProcessNodeId,
            /// Переход при невыполненном условии.
            on_false: BusinessProcessNodeId,
        },
        /// Закрытие абонемента.
        MembershipClose {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Продление абонемента.
        MembershipExtend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Число дней для прибавления к дате окончания.
            days: PositiveInt,
            /// Причина продления.
            reason: Vec<TextFragment>,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Создание системной задачи.
        TaskCreate {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Заголовок задачи.
            title: Vec<TextFragment>,
            /// Описание задачи.
            description: Vec<TextFragment>,
            /// Срок в календарных днях от выполнения, если задан.
            due_in_days: Option<u32>,
            /// Исполнитель или явный выбор оставить задачу неназначенной.
            assignee: TaskAssignee,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Отправка внутреннего уведомления.
        NotificationSend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Получатель уведомления.
            recipient: NotificationRecipient,
            /// Заголовок уведомления.
            title: Vec<TextFragment>,
            /// Текст уведомления.
            text: Vec<TextFragment>,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Отправка email.
        EmailSend {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
            /// Получатель письма.
            recipient: EmailRecipient,
            /// Тема письма.
            subject: Vec<TextFragment>,
            /// Текст письма.
            text: Vec<TextFragment>,
            /// Следующий узел.
            next: BusinessProcessNodeId,
        },
        /// Завершение процесса.
        End {
            /// Идентификатор узла.
            id: BusinessProcessNodeId,
        },
    }
}

impl PublishedNode {
    /// Устойчивый идентификатор узла.
    pub fn id(&self) -> BusinessProcessNodeId {
        match self {
            Self::Start { id, .. }
            | Self::Condition { id, .. }
            | Self::MembershipClose { id, .. }
            | Self::MembershipExtend { id, .. }
            | Self::TaskCreate { id, .. }
            | Self::NotificationSend { id, .. }
            | Self::EmailSend { id, .. }
            | Self::End { id } => *id,
        }
    }
}

object_model! {
    "TaskAssignee", [tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields],
    /// Способ назначения задачи. В черновике выбранный сотрудник может быть ещё не указан.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TaskAssignee<E = EmployeeId> {
        /// Оставить задачу без исполнителя.
        #[serde(deserialize_with = "deserialize_recipient_without_fields")]
        Unassigned,
        /// Назначить конкретному сотруднику.
        Employee {
            /// Выбранный сотрудник.
            employee_id: E,
        },
        /// Назначить сотруднику, выдавшему абонемент.
        #[serde(deserialize_with = "deserialize_recipient_without_fields")]
        Issuer,
    }
}

object_model! {
    "NotificationRecipient", [tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields],
    /// Получатель внутреннего уведомления.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum NotificationRecipient<E = EmployeeId> {
        /// Конкретный сотрудник.
        Employee {
            /// Выбранный сотрудник.
            employee_id: E,
        },
        /// Сотрудник, выдавший абонемент.
        #[serde(deserialize_with = "deserialize_recipient_without_fields")]
        Issuer,
    }
}

object_model! {
    "EmailRecipient", [tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields],
    /// Получатель письма.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum EmailRecipient<E = EmployeeId> {
        /// Основной email клиента.
        #[serde(deserialize_with = "deserialize_recipient_without_fields")]
        ClientPrimaryEmail,
        /// Адрес конкретного сотрудника.
        Employee {
            /// Выбранный сотрудник.
            employee_id: E,
        },
        /// Адрес сотрудника, выдавшего абонемент.
        #[serde(deserialize_with = "deserialize_recipient_without_fields")]
        Issuer,
    }
}

/// Проверяет поля варианта после чтения `type`, поскольку Serde игнорирует их для unit-вариантов.
fn deserialize_recipient_without_fields<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NoFields {}

    NoFields::deserialize(deserializer).map(|_| ())
}

object_model! {
    "TextFragment", [tag = "type", rename_all = "snake_case", deny_unknown_fields],
    /// Один фрагмент текста для подстановки значений из контекста шага.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum TextFragment {
        /// Буквальный пользовательский текст.
        Text {
            /// Содержимое фрагмента.
            text: String,
        },
        /// Ссылка на разрешённое поле.
        Field {
            /// Поле, значение которого подставляется при выполнении.
            field: TextField,
        },
    }
}

string_enum! {
    "TextField", [rename_all = "snake_case"],
    /// Разрешённое поле для подстановки в текст.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum TextField {
        /// Имя клиента.
        ClientName,
        /// Название абонемента.
        MembershipName,
        /// Остаток занятий.
        RemainingSessions,
        /// Дата окончания абонемента.
        MembershipEndDate,
    }
}
