//! Шлюзы и допустимые виды сравнений над контекстом события.

use athletica_core::enums::TermPosition;

use super::deserialize_string_enum;

object_model! {
    "Condition", [tag = "type", rename_all = "snake_case", deny_unknown_fields],
    /// Условие шлюза с типом сравнения для черновика или опубликованного графа.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Condition<C> {
        /// Выполнены все вложенные условия.
        All {
            /// Вложенные условия.
            conditions: Vec<Condition<C>>,
        },
        /// Выполнено хотя бы одно вложенное условие.
        Any {
            /// Вложенные условия.
            conditions: Vec<Condition<C>>,
        },
        /// Сравнение поля с настроенным значением.
        Compare {
            /// Настройки сравнения.
            comparison: C,
        },
    }
}

object_model! {
    "DraftComparison", [deny_unknown_fields],
    /// Настройки редактируемого сравнения.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct DraftComparison {
        /// Выбранное поле.
        pub field: Option<ComparisonField>,
        /// Выбранный оператор.
        pub operator: Option<ComparisonOperator>,
        /// Введённое значение.
        pub value: Option<ComparisonValue>,
    }
}

object_model! {
    "Comparison", [deny_unknown_fields],
    /// Заполненное сравнение. Совместимость поля, оператора и значения проверяется при валидации графа.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Comparison {
        /// Проверяемое поле контекста.
        pub field: ComparisonField,
        /// Оператор сравнения.
        pub operator: ComparisonOperator,
        /// Значение для сравнения с полем.
        pub value: ComparisonValue,
    }
}

string_enum! {
    "ComparisonField", [rename_all = "snake_case"],
    /// Поле контекста, доступное в условии.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum ComparisonField {
        /// Состояние абонемента.
        MembershipState,
        /// Положение текущей даты относительно срока.
        TermPosition,
        /// Остаток занятий.
        RemainingSessions,
        /// Признак безлимитного абонемента.
        Unlimited,
        /// Состояние заморозки.
        FreezeState,
        /// Наличие сотрудника, выдавшего абонемент.
        IssuerPresent,
        /// Возможность выдавшего сотрудника работать в организации.
        IssuerAvailable,
        /// Наличие основного email клиента.
        ClientEmailPresent,
    }
}

string_enum! {
    "ComparisonOperator", [rename_all = "snake_case"],
    /// Оператор сравнения поля со значением.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum ComparisonOperator {
        /// Равно.
        Eq,
        /// Не равно.
        Ne,
        /// Меньше.
        Lt,
        /// Меньше или равно.
        Le,
        /// Больше.
        Gt,
        /// Больше или равно.
        Ge,
    }
}

object_model! {
    "ComparisonValue", [tag = "type", content = "value", rename_all = "snake_case", deny_unknown_fields],
    /// Значение известного типа для сравнения.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ComparisonValue {
        /// Логическое значение.
        Boolean(bool),
        /// Неотрицательное целое число занятий.
        Number(u32),
        /// Состояние абонемента.
        MembershipState(MembershipState),
        /// Положение относительно срока.
        TermPosition(#[serde(deserialize_with = "deserialize_string_enum")] TermPosition),
        /// Состояние заморозки.
        FreezeState(FreezeState),
    }
}

string_enum! {
    "MembershipState", [rename_all = "SCREAMING_SNAKE_CASE"],
    /// Состояние абонемента, доступное для сравнения.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MembershipState {
        /// Не активирован.
        Inactive,
        /// Активен.
        Active,
        /// Закрыт.
        Closed,
        /// Отозван.
        Revoked,
    }
}

string_enum! {
    "FreezeState", [rename_all = "SCREAMING_SNAKE_CASE"],
    /// Состояние заморозки относительно текущей даты.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FreezeState {
        /// У абонемента нет сохранённой заморозки.
        None,
        /// Заморозка запланирована.
        Scheduled,
        /// Заморозка действует.
        Active,
        /// Срок сохранённой заморозки закончился.
        Expired,
    }
}
