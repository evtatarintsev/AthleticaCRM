//! Проверки редактируемого черновика и полного графа перед публикацией или предпросмотром.

use std::collections::{HashMap, HashSet};

use athletica_core::ensure;
use athletica_core::errors::AppError;
use athletica_core::ids::BusinessProcessNodeId;
use athletica_core::values::kotlin_trim;
use i18n::{Lang, business_processes as messages};

use super::conditions::{
    Comparison, ComparisonField, ComparisonOperator, Condition, DraftComparison,
};
use super::nodes::{
    DraftNode, EmailRecipient, NotificationRecipient, PublishedNode, TaskAssignee, TextFragment,
};
use super::preparation::unsafe_header_char;
use super::registry::{self, EventCapabilities, NodeType, RecipientType, ValueType};
use super::{DraftDefinition, EventType, PublishedDefinition};

pub(super) const MAX_NODES: usize = 100;
const MAX_CONDITION_DEPTH: usize = 5;
const MAX_COMPARISONS: usize = 100;
const MAX_TEXT_CHARS: usize = 10_000;
const MAX_DEFINITION_BYTES: usize = 256 * 1024;

/// Проверяет возможность хранения черновика, сохраняя возможность незавершённых правок.
pub fn validate_draft(draft: &DraftDefinition, lang: Lang) -> Result<(), AppError> {
    ensure!(
        draft.nodes.len() <= MAX_NODES,
        "BUSINESS_PROCESS_NODE_LIMIT",
        messages::node_limit(lang, MAX_NODES)
    );

    let mut ids = HashSet::new();
    let capabilities = registry::for_event(draft.event_type);
    let mut comparisons = 0;
    for node in &draft.nodes {
        let id = node.id();
        if !ids.insert(id) {
            return Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_DUPLICATE_NODE",
                messages::DUPLICATE_NODE.get(lang),
            ));
        }
        ensure!(
            capabilities.node_types.contains(&NodeType::from(node)),
            "BUSINESS_PROCESS_UNSUPPORTED_NODE",
            messages::node_message(lang, id, messages::UNSUPPORTED_NODE.get(lang))
        );
        match node {
            DraftNode::Condition {
                condition: Some(condition),
                ..
            } => {
                check_condition_limits(condition, id, 1, &mut comparisons, &capabilities, lang)?;
            }
            DraftNode::MembershipExtend { reason, .. } => {
                check_text(reason.as_deref(), id, "reason", &capabilities, lang)?;
            }
            DraftNode::TaskCreate {
                title,
                description,
                assignee,
                ..
            } => {
                let recipient = assignee.map(|assignee| match assignee {
                    TaskAssignee::Unassigned => RecipientType::Unassigned,
                    TaskAssignee::Employee { .. } => RecipientType::Employee,
                    TaskAssignee::Issuer => RecipientType::Issuer,
                });
                check_recipient(recipient, capabilities.task_assignees, id, lang)?;
                check_text(title.as_deref(), id, "title", &capabilities, lang)?;
                check_text(
                    description.as_deref(),
                    id,
                    "description",
                    &capabilities,
                    lang,
                )?;
            }
            DraftNode::NotificationSend {
                recipient,
                title,
                text,
                ..
            } => {
                let recipient = recipient.map(|recipient| match recipient {
                    NotificationRecipient::Employee { .. } => RecipientType::Employee,
                    NotificationRecipient::Issuer => RecipientType::Issuer,
                });
                check_recipient(recipient, capabilities.notification_recipients, id, lang)?;
                check_text(title.as_deref(), id, "title", &capabilities, lang)?;
                check_text(text.as_deref(), id, "text", &capabilities, lang)?;
            }
            DraftNode::EmailSend {
                recipient,
                subject,
                text,
                ..
            } => {
                let recipient = recipient.map(|recipient| match recipient {
                    EmailRecipient::ClientPrimaryEmail => RecipientType::ClientPrimaryEmail,
                    EmailRecipient::Employee { .. } => RecipientType::Employee,
                    EmailRecipient::Issuer => RecipientType::Issuer,
                });
                check_recipient(recipient, capabilities.email_recipients, id, lang)?;
                check_text(subject.as_deref(), id, "subject", &capabilities, lang)?;
                check_text(text.as_deref(), id, "text", &capabilities, lang)?;
            }
            DraftNode::Start { .. }
            | DraftNode::Condition {
                condition: None, ..
            }
            | DraftNode::MembershipClose { .. }
            | DraftNode::End { .. } => {}
        }
    }

    let bytes = serde_json::to_vec(draft).map_err(|error| AppError::Internal(error.into()))?;
    ensure!(
        bytes.len() <= MAX_DEFINITION_BYTES,
        "BUSINESS_PROCESS_SIZE_LIMIT",
        messages::DEFINITION_SIZE_LIMIT.get(lang)
    );
    Ok(())
}

/// Проверяет возможность выбрать получателя для события.
fn check_recipient(
    recipient: Option<RecipientType>,
    allowed: &[RecipientType],
    id: BusinessProcessNodeId,
    lang: Lang,
) -> Result<(), AppError> {
    ensure!(
        recipient.is_none_or(|recipient| allowed.contains(&recipient)),
        "BUSINESS_PROCESS_UNSUPPORTED_RECIPIENT",
        messages::node_message(lang, id, messages::UNSUPPORTED_RECIPIENT.get(lang))
    );
    Ok(())
}

/// Проверяет длину буквальных фрагментов поля и допустимость записи в JSONB.
fn check_text(
    fragments: Option<&[TextFragment]>,
    id: BusinessProcessNodeId,
    field: &str,
    capabilities: &EventCapabilities,
    lang: Lang,
) -> Result<(), AppError> {
    let fragments = fragments.unwrap_or_default();
    for fragment in fragments {
        if let TextFragment::Field { field } = fragment {
            ensure!(
                capabilities.text_fields.contains(field),
                "BUSINESS_PROCESS_UNSUPPORTED_TEXT_FIELD",
                messages::node_message(lang, id, messages::UNSUPPORTED_TEXT_FIELD.get(lang))
            );
        }
    }
    let chars = fragments
        .iter()
        .filter_map(|fragment| match fragment {
            TextFragment::Text { text } => Some(text.chars()),
            TextFragment::Field { .. } => None,
        })
        .flatten();
    for (index, ch) in chars.enumerate() {
        if ch == '\0' {
            return Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_TEXT_INVALID",
                messages::text_contains_nul(lang, field),
            ));
        }
        if index == MAX_TEXT_CHARS {
            return Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_TEXT_LIMIT",
                messages::text_limit(lang, field, MAX_TEXT_CHARS),
            ));
        }
    }
    Ok(())
}

/// Собирает полный граф из черновика для публикации или предпросмотра на языке [lang].
pub fn validate_for_execution(
    draft: &DraftDefinition,
    lang: Lang,
) -> Result<PublishedDefinition, AppError> {
    validate_draft(draft, lang)?;

    let mut start = None;
    let mut nodes = Vec::with_capacity(draft.nodes.len());
    for node in &draft.nodes {
        let id = node.id();
        if matches!(node, DraftNode::Start { .. }) && start.replace(id).is_some() {
            return Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_START",
                messages::MULTIPLE_START_NODES.get(lang),
            ));
        }
        // Каждый вариант события задаёт собственный набор допустимых блоков.
        let published = match draft.event_type {
            EventType::MembershipExpired => publish_membership_node(node.clone(), lang)?,
        };
        nodes.push(published);
    }

    let start = start.ok_or_else(|| {
        AppError::domain(
            "BUSINESS_PROCESS_START",
            messages::START_NODE_REQUIRED.get(lang),
        )
    })?;
    if let Some(id) = draft.start_node_id {
        if id != start {
            return Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_START",
                messages::START_NODE_MISMATCH.get(lang),
            ));
        }
    } else {
        return Err(node_error(
            lang,
            start,
            "BUSINESS_PROCESS_START",
            messages::START_NODE_ID_REQUIRED.get(lang),
        ));
    }

    check_paths(&nodes, start, lang)?;
    Ok(PublishedDefinition {
        schema_version: draft.schema_version,
        event_type: draft.event_type,
        start_node_id: start,
        nodes,
    })
}

/// Проверяет глубину и общий бюджет сравнений, включая незаполненные сравнения.
fn check_condition_limits(
    condition: &Condition<DraftComparison>,
    id: BusinessProcessNodeId,
    depth: usize,
    comparisons: &mut usize,
    capabilities: &EventCapabilities,
    lang: Lang,
) -> Result<(), AppError> {
    if depth > MAX_CONDITION_DEPTH {
        return Err(node_error(
            lang,
            id,
            "BUSINESS_PROCESS_CONDITION_DEPTH",
            messages::condition_depth_limit(lang, MAX_CONDITION_DEPTH),
        ));
    }
    match condition {
        Condition::All { conditions } | Condition::Any { conditions } => {
            for condition in conditions {
                check_condition_limits(condition, id, depth + 1, comparisons, capabilities, lang)?;
            }
        }
        Condition::Compare { comparison } => {
            ensure!(
                comparison.field.is_none_or(|field| {
                    capabilities
                        .comparison_fields
                        .iter()
                        .any(|entry| entry.field == field)
                }),
                "BUSINESS_PROCESS_UNSUPPORTED_COMPARISON_FIELD",
                messages::node_message(lang, id, messages::UNSUPPORTED_COMPARISON_FIELD.get(lang))
            );
            *comparisons += 1;
            if *comparisons > MAX_COMPARISONS {
                return Err(node_error(
                    lang,
                    id,
                    "BUSINESS_PROCESS_COMPARISON_LIMIT",
                    messages::comparison_limit(lang, MAX_COMPARISONS),
                ));
            }
        }
    }
    Ok(())
}

/// Проверяет обязательные настройки блоков, доступных для истечения абонемента.
fn publish_membership_node(node: DraftNode, lang: Lang) -> Result<PublishedNode, AppError> {
    let id = node.id();
    Ok(match node {
        DraftNode::Start { next, .. } => PublishedNode::Start {
            id,
            next: required(next, id, "next", lang)?,
        },
        DraftNode::Condition {
            condition,
            on_true,
            on_false,
            ..
        } => PublishedNode::Condition {
            id,
            condition: publish_condition(required(condition, id, "condition", lang)?, id, lang)?,
            on_true: required(on_true, id, "onTrue", lang)?,
            on_false: required(on_false, id, "onFalse", lang)?,
        },
        DraftNode::MembershipClose { next, .. } => PublishedNode::MembershipClose {
            id,
            next: required(next, id, "next", lang)?,
        },
        DraftNode::MembershipExtend {
            days, reason, next, ..
        } => PublishedNode::MembershipExtend {
            id,
            days: required(days, id, "days", lang)?,
            reason: nonblank_text(reason, id, "reason", kotlin_trim, lang)?,
            next: required(next, id, "next", lang)?,
        },
        DraftNode::TaskCreate {
            title,
            description,
            due_in_days,
            assignee,
            next,
            ..
        } => PublishedNode::TaskCreate {
            id,
            title: nonblank_text(title, id, "title", kotlin_trim, lang)?,
            description: required(description, id, "description", lang)?,
            due_in_days,
            assignee: match required(assignee, id, "assignee", lang)? {
                TaskAssignee::Unassigned => TaskAssignee::Unassigned,
                TaskAssignee::Issuer => TaskAssignee::Issuer,
                TaskAssignee::Employee { employee_id } => TaskAssignee::Employee {
                    employee_id: required(employee_id, id, "assignee.employeeId", lang)?,
                },
            },
            next: required(next, id, "next", lang)?,
        },
        DraftNode::NotificationSend {
            title,
            text,
            recipient,
            next,
            ..
        } => PublishedNode::NotificationSend {
            id,
            recipient: match required(recipient, id, "recipient", lang)? {
                NotificationRecipient::Issuer => NotificationRecipient::Issuer,
                NotificationRecipient::Employee { employee_id } => {
                    NotificationRecipient::Employee {
                        employee_id: required(employee_id, id, "recipient.employeeId", lang)?,
                    }
                }
            },
            title: nonblank_text(title, id, "title", str::trim, lang)?,
            text: nonblank_text(text, id, "text", str::trim, lang)?,
            next: required(next, id, "next", lang)?,
        },
        DraftNode::EmailSend {
            subject,
            text,
            recipient,
            next,
            ..
        } => PublishedNode::EmailSend {
            id,
            recipient: match required(recipient, id, "recipient", lang)? {
                EmailRecipient::ClientPrimaryEmail => EmailRecipient::ClientPrimaryEmail,
                EmailRecipient::Issuer => EmailRecipient::Issuer,
                EmailRecipient::Employee { employee_id } => EmailRecipient::Employee {
                    employee_id: required(employee_id, id, "recipient.employeeId", lang)?,
                },
            },
            subject: {
                if subject.as_deref().unwrap_or_default().iter().any(|fragment| {
                    matches!(fragment, TextFragment::Text { text } if text.chars().any(unsafe_header_char))
                }) {
                    return Err(node_error(
                        lang,
                        id,
                        "BUSINESS_PROCESS_EMAIL_SUBJECT",
                        messages::EMAIL_SUBJECT_INVALID.get(lang),
                    ));
                }
                nonblank_text(subject, id, "subject", str::trim, lang)?
            },
            text: nonblank_text(text, id, "text", str::trim, lang)?,
            next: required(next, id, "next", lang)?,
        },
        DraftNode::End { .. } => PublishedNode::End { id },
    })
}

/// Собирает условие из заполненных сравнений и непустых групп.
fn publish_condition(
    condition: Condition<DraftComparison>,
    id: BusinessProcessNodeId,
    lang: Lang,
) -> Result<Condition<Comparison>, AppError> {
    match condition {
        Condition::All { ref conditions } | Condition::Any { ref conditions }
            if conditions.is_empty() =>
        {
            Err(node_error(
                lang,
                id,
                "BUSINESS_PROCESS_CONDITION",
                messages::CONDITION_GROUP_EMPTY.get(lang),
            ))
        }
        Condition::All { conditions } => Ok(Condition::All {
            conditions: conditions
                .into_iter()
                .map(|condition| publish_condition(condition, id, lang))
                .collect::<Result<_, _>>()?,
        }),
        Condition::Any { conditions } => Ok(Condition::Any {
            conditions: conditions
                .into_iter()
                .map(|condition| publish_condition(condition, id, lang))
                .collect::<Result<_, _>>()?,
        }),
        Condition::Compare { comparison } => {
            let field = required(comparison.field, id, "condition.field", lang)?;
            let operator = required(comparison.operator, id, "condition.operator", lang)?;
            let value = required(comparison.value, id, "condition.value", lang)?;
            let comparison = Comparison {
                field,
                operator,
                value,
            };
            if !comparison_is_compatible(comparison) {
                return Err(node_error(
                    lang,
                    id,
                    "BUSINESS_PROCESS_CONDITION",
                    messages::COMPARISON_INCOMPATIBLE.get(lang),
                ));
            }
            Ok(Condition::Compare { comparison })
        }
    }
}

/// Проверяет совместимость настроек сравнения при публикации и вычислении.
pub(super) fn comparison_is_compatible(comparison: Comparison) -> bool {
    ValueType::from(comparison.field) == ValueType::from(comparison.value)
        && comparison_operators(comparison.field).contains(&comparison.operator)
}

/// Допустимые операторы сравнения для указанного поля контекста.
pub fn comparison_operators(field: ComparisonField) -> &'static [ComparisonOperator] {
    use ComparisonOperator::{Eq, Ge, Gt, Le, Lt, Ne};
    match field {
        ComparisonField::RemainingSessions => &[Eq, Ne, Lt, Le, Gt, Ge],
        ComparisonField::MembershipState
        | ComparisonField::TermPosition
        | ComparisonField::Unlimited
        | ComparisonField::FreezeState
        | ComparisonField::IssuerPresent
        | ComparisonField::IssuerAvailable
        | ComparisonField::ClientEmailPresent => &[Eq, Ne],
    }
}

/// Проверяет ссылки, достижимость и отсутствие циклов. Только конец может не иметь продолжения.
fn check_paths(
    nodes: &[PublishedNode],
    start: BusinessProcessNodeId,
    lang: Lang,
) -> Result<(), AppError> {
    let edges: HashMap<_, _> = nodes
        .iter()
        .map(|node| (node.id(), successors(node)))
        .collect();
    for node in nodes {
        for target in successors(node).into_iter().flatten() {
            if target == start {
                return Err(node_error(
                    lang,
                    node.id(),
                    "BUSINESS_PROCESS_START",
                    messages::TRANSITION_TO_START.get(lang),
                ));
            }
            if !edges.contains_key(&target) {
                return Err(node_error(
                    lang,
                    node.id(),
                    "BUSINESS_PROCESS_TRANSITION",
                    messages::transition_target_missing(lang, target),
                ));
            }
        }
    }
    let mut active = HashSet::new();
    let mut visited = HashSet::new();
    visit(start, &edges, &mut active, &mut visited, lang)?;
    for node in nodes {
        if !visited.contains(&node.id()) {
            return Err(node_error(
                lang,
                node.id(),
                "BUSINESS_PROCESS_UNREACHABLE",
                messages::NODE_UNREACHABLE.get(lang),
            ));
        }
    }
    Ok(())
}

/// Возвращает продолжения в порядке веток «да» и «нет».
fn successors(node: &PublishedNode) -> [Option<BusinessProcessNodeId>; 2] {
    match *node {
        PublishedNode::Start { next, .. }
        | PublishedNode::MembershipClose { next, .. }
        | PublishedNode::MembershipExtend { next, .. }
        | PublishedNode::TaskCreate { next, .. }
        | PublishedNode::NotificationSend { next, .. }
        | PublishedNode::EmailSend { next, .. } => [Some(next), None],
        PublishedNode::Condition {
            on_true, on_false, ..
        } => [Some(on_true), Some(on_false)],
        PublishedNode::End { .. } => [None, None],
    }
}

/// Отличает возврат в текущую ветку от повторной встречи уже проверенного узла.
fn visit(
    id: BusinessProcessNodeId,
    edges: &HashMap<BusinessProcessNodeId, [Option<BusinessProcessNodeId>; 2]>,
    active: &mut HashSet<BusinessProcessNodeId>,
    visited: &mut HashSet<BusinessProcessNodeId>,
    lang: Lang,
) -> Result<(), AppError> {
    if visited.contains(&id) {
        return Ok(());
    }
    if !active.insert(id) {
        return Err(node_error(
            lang,
            id,
            "BUSINESS_PROCESS_CYCLE",
            messages::NODE_IN_CYCLE.get(lang),
        ));
    }
    for target in edges[&id].into_iter().flatten() {
        visit(target, edges, active, visited, lang)?;
    }
    active.remove(&id);
    visited.insert(id);
    Ok(())
}

/// Требует заполненное поле настройки или перехода.
fn required<T>(
    value: Option<T>,
    id: BusinessProcessNodeId,
    field: &str,
    lang: Lang,
) -> Result<T, AppError> {
    value.ok_or_else(|| {
        node_error(
            lang,
            id,
            "BUSINESS_PROCESS_INCOMPLETE",
            messages::field_required(lang, field),
        )
    })
}

/// Проверяет, что текст содержит непустой после [trim] фрагмент или настроенную подстановку.
fn nonblank_text(
    value: Option<Vec<TextFragment>>,
    id: BusinessProcessNodeId,
    field: &str,
    trim: fn(&str) -> &str,
    lang: Lang,
) -> Result<Vec<TextFragment>, AppError> {
    let fragments = required(value, id, field, lang)?;
    if fragments.iter().any(|fragment| match fragment {
        TextFragment::Text { text } => !trim(text).is_empty(),
        TextFragment::Field { .. } => true,
    }) {
        Ok(fragments)
    } else {
        Err(node_error(
            lang,
            id,
            "BUSINESS_PROCESS_INCOMPLETE",
            messages::field_required(lang, field),
        ))
    }
}

/// Формирует ошибку с идентификатором проблемного узла.
fn node_error(
    lang: Lang,
    id: BusinessProcessNodeId,
    code: &str,
    message: impl AsRef<str>,
) -> AppError {
    AppError::domain(code, messages::node_message(lang, id, message.as_ref()))
}

#[cfg(test)]
mod tests;
