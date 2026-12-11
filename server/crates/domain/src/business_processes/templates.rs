//! Встроенный каталог и создание независимых редактируемых копий.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::TermPosition;
use athletica_core::errors::AppError;
use athletica_core::ids::BusinessProcessNodeId;
use athletica_core::values::{NonBlankName, PositiveInt};
use i18n::{Lang, business_processes as messages};
use jiff::Timestamp;
use sqlx::{PgConnection, Postgres, Transaction};

use super::bindings::lock_for_change;
use super::conditions::{
    ComparisonField as Field, ComparisonOperator, ComparisonValue as Value, Condition,
    DraftComparison, MembershipState,
};
use super::drafts::{Draft, event_key, insert_draft, require_manage};
use super::nodes::{DraftNode, NotificationRecipient, TaskAssignee, TextField, TextFragment};
use super::publication::publish;
use super::validation::validate_for_execution;
use super::{DraftDefinition, EventType, Layout, Position, SchemaVersion};

/// Готовая реакция на истечение срока абонемента.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// Закрыть абонемент без остатка, иначе оставить задачу для ручной проверки.
    ReviewRemaining,
    /// Закрыть абонемент независимо от остатка.
    CloseExpired,
    /// Продлить абонемент и уведомить выдавшего сотрудника, если он доступен.
    ExtendAndNotify,
}

impl Template {
    /// Стартовый процесс новой организации.
    pub const DEFAULT: Self = Self::ReviewRemaining;

    /// Шаблоны в порядке показа в каталоге.
    pub const ALL: [Self; 3] = [
        Self::ReviewRemaining,
        Self::CloseExpired,
        Self::ExtendAndNotify,
    ];

    /// Устойчивый ключ, который хранится вместе с установленной копией.
    pub fn key(self) -> &'static str {
        match self {
            Self::ReviewRemaining => "review_remaining",
            Self::CloseExpired => "close_expired",
            Self::ExtendAndNotify => "extend_and_notify",
        }
    }

    /// Ревизия определения и начальных текстов шаблона.
    pub fn revision(self) -> i32 {
        match self {
            Self::ReviewRemaining | Self::CloseExpired | Self::ExtendAndNotify => 1,
        }
    }

    /// Событие начала процесса.
    pub fn event_type(self) -> EventType {
        EventType::MembershipExpired
    }

    /// Название шаблона и нового черновика.
    pub fn name(self, lang: Lang) -> &'static str {
        match self {
            Self::ReviewRemaining => messages::TEMPLATE_REVIEW_NAME,
            Self::CloseExpired => messages::TEMPLATE_CLOSE_NAME,
            Self::ExtendAndNotify => messages::TEMPLATE_EXTEND_NAME,
        }
        .get(lang)
    }

    /// Описание реакции в каталоге.
    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            Self::ReviewRemaining => messages::TEMPLATE_REVIEW_DESCRIPTION,
            Self::CloseExpired => messages::TEMPLATE_CLOSE_DESCRIPTION,
            Self::ExtendAndNotify => messages::TEMPLATE_EXTEND_DESCRIPTION,
        }
        .get(lang)
    }

    /// Находит шаблон по ключу каталога.
    pub fn by_key(key: &str, lang: Lang) -> Result<Self, AppError> {
        Self::ALL
            .into_iter()
            .find(|template| template.key() == key)
            .ok_or_else(|| {
                AppError::domain(
                    "BUSINESS_PROCESS_TEMPLATE_NOT_FOUND",
                    messages::TEMPLATE_NOT_FOUND.get(lang),
                )
            })
    }

    /// Собирает локализованный граф с новыми идентификаторами узлов и позициями на канве.
    fn new_draft(self, lang: Lang) -> Result<(DraftDefinition, Layout), AppError> {
        let start = BusinessProcessNodeId::generate();
        let active_and_expired = BusinessProcessNodeId::generate();
        let action = BusinessProcessNodeId::generate();
        let end = BusinessProcessNodeId::generate();
        let mut nodes = Vec::new();
        let mut layout = Layout::default();
        let mut add = |node: DraftNode, x, y| {
            layout.positions.insert(node.id(), Position { x, y });
            nodes.push(node);
        };

        add(
            DraftNode::Start {
                id: start,
                next: Some(active_and_expired),
            },
            0.0,
            0.0,
        );
        add(
            gateway(
                active_and_expired,
                Condition::All {
                    conditions: vec![
                        equals(
                            Field::MembershipState,
                            Value::MembershipState(MembershipState::Active),
                        ),
                        equals(
                            Field::TermPosition,
                            Value::TermPosition(TermPosition::Expired),
                        ),
                    ],
                },
                action,
                end,
            ),
            0.0,
            160.0,
        );

        let end_y = match self {
            Self::ReviewRemaining => {
                let close = BusinessProcessNodeId::generate();
                let review = BusinessProcessNodeId::generate();
                add(
                    gateway(
                        action,
                        equals(Field::RemainingSessions, Value::Number(0)),
                        close,
                        review,
                    ),
                    0.0,
                    320.0,
                );
                add(
                    DraftNode::MembershipClose {
                        id: close,
                        next: Some(end),
                    },
                    -280.0,
                    480.0,
                );
                add(
                    DraftNode::TaskCreate {
                        id: review,
                        title: Some(vec![literal(
                            messages::TEMPLATE_REVIEW_TASK_TITLE.get(lang),
                        )]),
                        description: Some(vec![
                            literal(messages::TEMPLATE_REVIEW_TASK_MEMBERSHIP.get(lang)),
                            field(TextField::MembershipName),
                            literal(messages::TEMPLATE_REVIEW_TASK_END_DATE.get(lang)),
                            field(TextField::MembershipEndDate),
                        ]),
                        due_in_days: None,
                        assignee: Some(TaskAssignee::Unassigned),
                        next: Some(end),
                    },
                    280.0,
                    480.0,
                );
                640.0
            }
            Self::CloseExpired => {
                add(
                    DraftNode::MembershipClose {
                        id: action,
                        next: Some(end),
                    },
                    0.0,
                    320.0,
                );
                480.0
            }
            Self::ExtendAndNotify => {
                let issuer_available = BusinessProcessNodeId::generate();
                let notify = BusinessProcessNodeId::generate();
                add(
                    DraftNode::MembershipExtend {
                        id: action,
                        days: Some(PositiveInt::try_from(7)?),
                        reason: Some(vec![literal(messages::TEMPLATE_EXTEND_REASON.get(lang))]),
                        next: Some(issuer_available),
                    },
                    0.0,
                    320.0,
                );
                add(
                    gateway(
                        issuer_available,
                        equals(Field::IssuerAvailable, Value::Boolean(true)),
                        notify,
                        end,
                    ),
                    0.0,
                    480.0,
                );
                add(
                    DraftNode::NotificationSend {
                        id: notify,
                        recipient: Some(NotificationRecipient::Issuer),
                        title: Some(vec![literal(
                            messages::TEMPLATE_EXTEND_NOTIFICATION_TITLE.get(lang),
                        )]),
                        text: Some(vec![
                            field(TextField::MembershipName),
                            literal(messages::TEMPLATE_EXTEND_NOTIFICATION_END_DATE.get(lang)),
                            field(TextField::MembershipEndDate),
                        ]),
                        next: Some(end),
                    },
                    0.0,
                    640.0,
                );
                800.0
            }
        };
        add(DraftNode::End { id: end }, 560.0, end_y);

        Ok((
            DraftDefinition {
                schema_version: SchemaVersion::V1,
                event_type: self.event_type(),
                start_node_id: Some(start),
                nodes,
            },
            layout,
        ))
    }
}

/// Устанавливает [template] как новый черновик с локализованными текстами.
pub async fn install_template(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    template: Template,
    lang: Lang,
) -> Result<Draft, AppError> {
    if let Actor::Employee(ctx) = actor {
        require_manage(ctx)?;
    }
    let (definition, layout) = template.new_draft(lang)?;
    validate_for_execution(&definition, lang)?;
    insert_draft(
        actor,
        conn,
        NonBlankName::try_from(template.name(lang).to_owned())?,
        definition,
        layout,
        Some((template.key(), template.revision())),
    )
    .await
}

/// Устанавливает и публикует стартовый процесс в [tx], если организация [ctx] ещё не меняла назначение.
pub async fn install_default_process(
    ctx: &EmployeeCtx,
    tx: &mut Transaction<'_, Postgres>,
    now: Timestamp,
) -> Result<(), AppError> {
    require_manage(ctx)?;
    let template = Template::DEFAULT;
    let (_, revision) = lock_for_change(tx, ctx.org_id, event_key(template.event_type())).await?;
    if revision == 0 {
        let draft = install_template(Actor::Employee(ctx), tx, template, ctx.lang).await?;
        publish(ctx, tx, draft.id, draft.revision, revision, now).await?;
    }
    Ok(())
}

/// Сравнивает зарегистрированное поле с типизированным значением.
fn equals(field: Field, value: Value) -> Condition<DraftComparison> {
    Condition::Compare {
        comparison: DraftComparison {
            field: Some(field),
            operator: Some(ComparisonOperator::Eq),
            value: Some(value),
        },
    }
}

/// Создаёт шлюз с двумя заполненными переходами.
fn gateway(
    id: BusinessProcessNodeId,
    condition: Condition<DraftComparison>,
    on_true: BusinessProcessNodeId,
    on_false: BusinessProcessNodeId,
) -> DraftNode {
    DraftNode::Condition {
        id,
        condition: Some(condition),
        on_true: Some(on_true),
        on_false: Some(on_false),
    }
}

/// Добавляет буквальный текст в текстовую подстановку.
fn literal(text: &str) -> TextFragment {
    TextFragment::Text { text: text.into() }
}

/// Добавляет ссылку на поле контекста в текстовую подстановку.
fn field(field: TextField) -> TextFragment {
    TextFragment::Field { field }
}

#[cfg(test)]
mod tests;
