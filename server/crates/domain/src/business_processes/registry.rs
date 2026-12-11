//! Возможности редактора и ограничения контекста события.

use serde::Serialize;

use super::EventType;
use super::conditions::{ComparisonField, ComparisonOperator, ComparisonValue};
use super::nodes::{DraftNode, TextField};
use super::validation::comparison_operators;

/// События, доступные для запуска процессов организации.
pub const EVENTS: &[EventType] = &[EventType::MembershipExpired];

/// Тип блока, доступный в редакторе.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    /// Начало.
    Start,
    /// Условный шлюз.
    Condition,
    /// Закрытие абонемента.
    MembershipClose,
    /// Продление абонемента.
    MembershipExtend,
    /// Создание задачи.
    TaskCreate,
    /// Внутреннее уведомление.
    NotificationSend,
    /// Письмо.
    EmailSend,
    /// Завершение.
    End,
}

impl From<&DraftNode> for NodeType {
    fn from(node: &DraftNode) -> Self {
        match node {
            DraftNode::Start { .. } => Self::Start,
            DraftNode::Condition { .. } => Self::Condition,
            DraftNode::MembershipClose { .. } => Self::MembershipClose,
            DraftNode::MembershipExtend { .. } => Self::MembershipExtend,
            DraftNode::TaskCreate { .. } => Self::TaskCreate,
            DraftNode::NotificationSend { .. } => Self::NotificationSend,
            DraftNode::EmailSend { .. } => Self::EmailSend,
            DraftNode::End { .. } => Self::End,
        }
    }
}

/// Тип значения, подходящего для сравнения с полем.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    /// Логическое значение.
    Boolean,
    /// Неотрицательное целое число.
    Number,
    /// Состояние абонемента.
    MembershipState,
    /// Положение относительно срока.
    TermPosition,
    /// Состояние заморозки.
    FreezeState,
}

impl From<ComparisonField> for ValueType {
    fn from(field: ComparisonField) -> Self {
        match field {
            ComparisonField::MembershipState => Self::MembershipState,
            ComparisonField::TermPosition => Self::TermPosition,
            ComparisonField::RemainingSessions => Self::Number,
            ComparisonField::FreezeState => Self::FreezeState,
            ComparisonField::Unlimited
            | ComparisonField::IssuerPresent
            | ComparisonField::IssuerAvailable
            | ComparisonField::ClientEmailPresent => Self::Boolean,
        }
    }
}

impl From<ComparisonValue> for ValueType {
    fn from(value: ComparisonValue) -> Self {
        match value {
            ComparisonValue::Boolean(_) => Self::Boolean,
            ComparisonValue::Number(_) => Self::Number,
            ComparisonValue::MembershipState(_) => Self::MembershipState,
            ComparisonValue::TermPosition(_) => Self::TermPosition,
            ComparisonValue::FreezeState(_) => Self::FreezeState,
        }
    }
}

/// Возможности сравнения для поля из контекста события.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldCapability {
    /// Поле, доступное в шлюзе.
    pub field: ComparisonField,
    /// Допустимый тип значения.
    pub value_type: ValueType,
    /// Допустимые операции.
    pub operators: &'static [ComparisonOperator],
}

/// Возможности, предоставляемые событием для настройки процесса.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventCapabilities {
    /// Событие начала процесса.
    pub event_type: EventType,
    /// Регистрируемые типы блоков.
    pub node_types: &'static [NodeType],
    /// Поля, доступные для сравнения.
    pub comparison_fields: Vec<FieldCapability>,
    /// Поля для подстановки в текст.
    pub text_fields: &'static [TextField],
    /// Варианты назначения задач.
    pub task_assignees: &'static [RecipientType],
    /// Варианты получателя уведомления.
    pub notification_recipients: &'static [RecipientType],
    /// Варианты получателя письма.
    pub email_recipients: &'static [RecipientType],
}

/// Источник исполнителя или получателя. Допустимые варианты зависят от блока.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipientType {
    /// Оставить задачу без исполнителя.
    Unassigned,
    /// Выбрать сотрудника.
    Employee,
    /// Использовать сотрудника, выдавшего абонемент.
    Issuer,
    /// Использовать основной email клиента.
    ClientPrimaryEmail,
}

/// Возвращает возможности [event_type], общие для редактора и валидации.
pub fn for_event(event_type: EventType) -> EventCapabilities {
    match event_type {
        EventType::MembershipExpired => EventCapabilities {
            event_type,
            node_types: &[
                NodeType::Start,
                NodeType::Condition,
                NodeType::MembershipClose,
                NodeType::MembershipExtend,
                NodeType::TaskCreate,
                NodeType::NotificationSend,
                NodeType::EmailSend,
                NodeType::End,
            ],
            comparison_fields: [
                ComparisonField::MembershipState,
                ComparisonField::TermPosition,
                ComparisonField::RemainingSessions,
                ComparisonField::Unlimited,
                ComparisonField::FreezeState,
                ComparisonField::IssuerPresent,
                ComparisonField::IssuerAvailable,
                ComparisonField::ClientEmailPresent,
            ]
            .into_iter()
            .map(|field| FieldCapability {
                field,
                value_type: field.into(),
                operators: comparison_operators(field),
            })
            .collect(),
            text_fields: &[
                TextField::ClientName,
                TextField::MembershipName,
                TextField::RemainingSessions,
                TextField::MembershipEndDate,
            ],
            task_assignees: &[
                RecipientType::Unassigned,
                RecipientType::Employee,
                RecipientType::Issuer,
            ],
            notification_recipients: &[RecipientType::Employee, RecipientType::Issuer],
            email_recipients: &[
                RecipientType::ClientPrimaryEmail,
                RecipientType::Employee,
                RecipientType::Issuer,
            ],
        },
    }
}
