//! Проверки редактируемого черновика и полного графа перед публикацией или предпросмотром.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::BusinessProcessNodeId;
use athletica_core::values::kotlin_trim;
use i18n::{Lang, business_processes as messages};
use serde::Serialize;
use sqlx::PgConnection;

use super::conditions::{
    Comparison, ComparisonField, ComparisonOperator, Condition, DraftComparison,
};
use super::drafts::{employee_reference_issues, require_manage};
use super::nodes::{
    DraftNode, EmailRecipient, NotificationRecipient, PublishedNode, TaskAssignee, TextFragment,
};
use super::preparation::unsafe_header_char;
use super::registry::{self, EventCapabilities, NodeType, RecipientType, ValueType};
use super::{DraftDefinition, PublishedDefinition};

pub(super) const MAX_NODES: usize = 100;
const MAX_CONDITION_DEPTH: usize = 5;
const MAX_COMPARISONS: usize = 100;
const MAX_TEXT_CHARS: usize = 10_000;
const MAX_DEFINITION_BYTES: usize = 256 * 1024;

/// Адрес исправления на схеме или в форме блока.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum Target {
    /// Поле предметной формы.
    Field {
        /// Узел, которому принадлежит поле.
        node_id: BusinessProcessNodeId,
        /// Путь от корня сохранённого узла.
        path: String,
    },
    /// Выход на схеме.
    Output {
        /// Исходный узел.
        node_id: BusinessProcessNodeId,
        /// Ключ перехода в определении узла.
        output: Output,
    },
    /// Узел целиком.
    Node {
        /// Идентификатор узла.
        node_id: BusinessProcessNodeId,
    },
    /// Команда восстановления или назначения старта.
    Start {
        /// Блок для назначения, если он есть.
        node_id: Option<BusinessProcessNodeId>,
    },
    /// Палитра и пределы размера схемы.
    Palette,
}

/// Ключ перехода в определении узла.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Output {
    /// Последовательный переход.
    Next,
    /// Переход при выполненном условии.
    OnTrue,
    /// Переход при невыполненном условии.
    OnFalse,
}

impl Output {
    /// Имя поля в сохранённой схеме.
    fn key(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::OnTrue => "onTrue",
            Self::OnFalse => "onFalse",
        }
    }
}

/// Проблема схемы, не позволяющая запустить процесс.
#[derive(Debug, Serialize)]
pub struct Issue {
    /// Машиночитаемый код.
    pub code: String,
    /// Адрес исправления.
    pub target: Target,
    scope: &'static str,
    #[serde(skip)]
    message: String,
}

impl Issue {
    /// Формирует проблему с областью по адресу.
    fn new(target: Target, code: &str, message: impl Into<String>) -> Self {
        let scope = match target {
            Target::Start { .. } | Target::Palette => "process",
            _ => "node",
        };
        Self {
            code: code.to_owned(),
            target,
            scope,
            message: message.into(),
        }
    }

    /// Проблема с адресом поля и совместимым текстом общей ошибки.
    pub(super) fn field(
        id: BusinessProcessNodeId,
        path: &str,
        code: &str,
        message: &str,
        lang: Lang,
    ) -> Self {
        Self::new(
            Target::Field {
                node_id: id,
                path: path.to_owned(),
            },
            code,
            messages::node_message(lang, id, message),
        )
    }

    /// Проблема узла целиком.
    fn node(id: BusinessProcessNodeId, code: &str, message: &str, lang: Lang) -> Self {
        Self::new(
            Target::Node { node_id: id },
            code,
            messages::node_message(lang, id, message),
        )
    }

    /// Проблема исходящего перехода.
    fn output(
        id: BusinessProcessNodeId,
        output: Output,
        code: &str,
        message: &str,
        lang: Lang,
    ) -> Self {
        Self::new(
            Target::Output {
                node_id: id,
                output,
            },
            code,
            messages::node_message(lang, id, message),
        )
    }

    /// Бизнес-ошибка хранения или проверки шаблона.
    pub(super) fn into_domain(self) -> AppError {
        AppError::domain(self.code, self.message)
    }
}

/// Проверяет возможность хранения черновика, сохраняя возможность незавершённых правок.
pub fn validate_draft(draft: &DraftDefinition, lang: Lang) -> Result<(), AppError> {
    if let Some(issue) = definition_limit(draft, lang)? {
        return Err(issue.into_domain());
    }
    match storage_issues(draft, lang).into_iter().next() {
        Some(issue) => Err(issue.into_domain()),
        None => Ok(()),
    }
}

/// Ограничивает размер входа до обхода полей, связей и ссылок.
fn definition_limit(draft: &DraftDefinition, lang: Lang) -> Result<Option<Issue>, AppError> {
    if draft.nodes.len() > MAX_NODES {
        return Ok(Some(Issue::new(
            Target::Palette,
            "BUSINESS_PROCESS_NODE_LIMIT",
            messages::node_limit(lang, MAX_NODES),
        )));
    }
    match serde_json::to_writer(DefinitionBudget(MAX_DEFINITION_BYTES), draft) {
        Ok(()) => Ok(None),
        Err(error) if error.io_error_kind() == Some(io::ErrorKind::FileTooLarge) => {
            Ok(Some(Issue::new(
                Target::Palette,
                "BUSINESS_PROCESS_SIZE_LIMIT",
                messages::DEFINITION_SIZE_LIMIT.get(lang),
            )))
        }
        Err(error) => Err(AppError::Internal(error.into())),
    }
}

/// Считает байты сериализации до предела без копии определения.
struct DefinitionBudget(usize);

impl Write for DefinitionBudget {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(bytes.len())
            .ok_or(io::ErrorKind::FileTooLarge)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Собирает проблемы представления и допустимости полей для события.
fn storage_issues(draft: &DraftDefinition, lang: Lang) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut ids = HashSet::new();
    let capabilities = registry::for_event(draft.event_type);
    let mut comparisons = 0;
    for node in &draft.nodes {
        let id = node.id();
        if !ids.insert(id) {
            issues.push(Issue::node(
                id,
                "BUSINESS_PROCESS_DUPLICATE_NODE",
                messages::DUPLICATE_NODE.get(lang),
                lang,
            ));
        }
        if !capabilities.node_types.contains(&NodeType::from(node)) {
            issues.push(Issue::node(
                id,
                "BUSINESS_PROCESS_UNSUPPORTED_NODE",
                messages::UNSUPPORTED_NODE.get(lang),
                lang,
            ));
        }
        let check_fragments =
            |issues: &mut Vec<Issue>, fragments: Option<&[TextFragment]>, field| {
                issues.extend(text_issues(fragments, id, field, &capabilities, lang));
            };
        let check_recipient = |issues: &mut Vec<Issue>,
                               recipient: Option<RecipientType>,
                               allowed: &[RecipientType],
                               field| {
            if recipient.is_some_and(|recipient| !allowed.contains(&recipient)) {
                issues.push(Issue::field(
                    id,
                    field,
                    "BUSINESS_PROCESS_UNSUPPORTED_RECIPIENT",
                    messages::UNSUPPORTED_RECIPIENT.get(lang),
                    lang,
                ));
            }
        };
        match node {
            DraftNode::Condition {
                condition: Some(condition),
                ..
            } => {
                ConditionLimits {
                    id,
                    comparisons: &mut comparisons,
                    capabilities: &capabilities,
                    lang,
                    issues: &mut issues,
                }
                .check(condition, 1, "condition".to_owned());
            }
            DraftNode::MembershipExtend { reason, .. } => {
                check_fragments(&mut issues, reason.as_deref(), "reason");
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
                check_recipient(
                    &mut issues,
                    recipient,
                    capabilities.task_assignees,
                    "assignee",
                );
                check_fragments(&mut issues, title.as_deref(), "title");
                check_fragments(&mut issues, description.as_deref(), "description");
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
                check_recipient(
                    &mut issues,
                    recipient,
                    capabilities.notification_recipients,
                    "recipient",
                );
                check_fragments(&mut issues, title.as_deref(), "title");
                check_fragments(&mut issues, text.as_deref(), "text");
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
                check_recipient(
                    &mut issues,
                    recipient,
                    capabilities.email_recipients,
                    "recipient",
                );
                check_fragments(&mut issues, subject.as_deref(), "subject");
                check_fragments(&mut issues, text.as_deref(), "text");
            }
            DraftNode::Start { .. }
            | DraftNode::Condition {
                condition: None, ..
            }
            | DraftNode::MembershipClose { .. }
            | DraftNode::End { .. } => {}
        }
    }

    issues
}

/// Проверяет наличие подстановок, допустимость записи и длину текстового поля.
fn text_issues(
    fragments: Option<&[TextFragment]>,
    id: BusinessProcessNodeId,
    field: &str,
    capabilities: &EventCapabilities,
    lang: Lang,
) -> Vec<Issue> {
    let fragments = fragments.unwrap_or_default();
    let mut issues = Vec::new();
    if fragments.iter().any(|fragment| {
        matches!(fragment, TextFragment::Field { field } if !capabilities.text_fields.contains(field))
    }) {
        issues.push(Issue::field(id, field, "BUSINESS_PROCESS_UNSUPPORTED_TEXT_FIELD", messages::UNSUPPORTED_TEXT_FIELD.get(lang), lang));
    }
    let mut length = 0;
    let mut contains_nul = false;
    for fragment in fragments {
        if let TextFragment::Text { text } = fragment {
            length += text.chars().count();
            contains_nul |= text.contains('\0');
        }
    }
    if contains_nul {
        issues.push(Issue::field(
            id,
            field,
            "BUSINESS_PROCESS_TEXT_INVALID",
            &messages::text_contains_nul(lang, field),
            lang,
        ));
    }
    if length > MAX_TEXT_CHARS {
        issues.push(Issue::field(
            id,
            field,
            "BUSINESS_PROCESS_TEXT_LIMIT",
            &messages::text_limit(lang, field, MAX_TEXT_CHARS),
            lang,
        ));
    }
    issues
}

/// Проверяет настройки и связи текущей схемы с учётом сотрудников организации.
pub async fn validate(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    draft: &DraftDefinition,
) -> Result<Vec<Issue>, AppError> {
    Ok(check(ctx, conn, draft, false).await?.0)
}

/// Проверяет ту же схему перед исполнением, блокируя ссылки при публикации.
pub(super) async fn prepare_execution(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    draft: &DraftDefinition,
    lock_employees: bool,
) -> Result<PublishedDefinition, AppError> {
    let (issues, published) = check(ctx, conn, draft, lock_employees).await?;
    if let Some(first) = issues.first() {
        let details =
            serde_json::to_value(&issues).map_err(|error| AppError::Internal(error.into()))?;
        return Err(AppError::BusinessProcessValidation {
            code: first.code.clone(),
            message: first.message.clone(),
            issues: details,
        });
    }
    published.ok_or_else(|| anyhow::anyhow!("Проверенная схема не собрана").into())
}

/// Проверка схемы и ссылок для всех команд редактора.
async fn check(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    draft: &DraftDefinition,
    lock_employees: bool,
) -> Result<(Vec<Issue>, Option<PublishedDefinition>), AppError> {
    require_manage(ctx)?;
    if let Some(issue) = definition_limit(draft, ctx.lang)? {
        return Ok((vec![issue], None));
    }
    let (mut issues, published) = check_definition(draft, ctx.lang);
    issues.extend(employee_reference_issues(ctx, conn, draft, lock_employees).await?);
    Ok((issues, published))
}

/// Проверяет и собирает определение встроенного шаблона без ссылок организации.
pub fn validate_for_execution(
    draft: &DraftDefinition,
    lang: Lang,
) -> Result<PublishedDefinition, AppError> {
    if let Some(issue) = definition_limit(draft, lang)? {
        return Err(issue.into_domain());
    }
    let (issues, published) = check_definition(draft, lang);
    if let Some(first) = issues.into_iter().next() {
        return Err(first.into_domain());
    }
    published.ok_or_else(|| anyhow::anyhow!("Проверенная схема не собрана").into())
}

/// Проверяет поля и связи схемы допустимого размера и собирает узлы для исполнения.
fn check_definition(
    draft: &DraftDefinition,
    lang: Lang,
) -> (Vec<Issue>, Option<PublishedDefinition>) {
    let mut issues = storage_issues(draft, lang);
    let start = check_graph(draft, lang, &mut issues);
    let mut nodes = Vec::with_capacity(draft.nodes.len());
    for node in &draft.nodes {
        if let Some(node) = (NodeCheck {
            id: node.id(),
            lang,
            issues: &mut issues,
        })
        .publish(node.clone())
        {
            nodes.push(node);
        }
    }
    let published = start
        .filter(|_| issues.is_empty())
        .map(|start_node_id| PublishedDefinition {
            schema_version: draft.schema_version,
            event_type: draft.event_type,
            start_node_id,
            nodes,
        });
    (issues, published)
}

/// Общий бюджет условий, включая незаполненные строки.
struct ConditionLimits<'a> {
    id: BusinessProcessNodeId,
    comparisons: &'a mut usize,
    capabilities: &'a EventCapabilities,
    lang: Lang,
    issues: &'a mut Vec<Issue>,
}

impl ConditionLimits<'_> {
    /// Проверяет глубину, число и допустимые поля сравнений.
    fn check(&mut self, condition: &Condition<DraftComparison>, depth: usize, path: String) {
        if depth > MAX_CONDITION_DEPTH {
            self.issues.push(Issue::field(
                self.id,
                &path,
                "BUSINESS_PROCESS_CONDITION_DEPTH",
                &messages::condition_depth_limit(self.lang, MAX_CONDITION_DEPTH),
                self.lang,
            ));
            return;
        }
        match condition {
            Condition::All { conditions } | Condition::Any { conditions } => {
                for (index, condition) in conditions.iter().enumerate() {
                    self.check(condition, depth + 1, format!("{path}.conditions[{index}]"));
                }
            }
            Condition::Compare { comparison } => {
                if comparison.field.is_some_and(|field| {
                    !self
                        .capabilities
                        .comparison_fields
                        .iter()
                        .any(|entry| entry.field == field)
                }) {
                    self.issues.push(Issue::field(
                        self.id,
                        &format!("{path}.comparison.field"),
                        "BUSINESS_PROCESS_UNSUPPORTED_COMPARISON_FIELD",
                        messages::UNSUPPORTED_COMPARISON_FIELD.get(self.lang),
                        self.lang,
                    ));
                }
                *self.comparisons += 1;
                if *self.comparisons == MAX_COMPARISONS + 1 {
                    self.issues.push(Issue::field(
                        self.id,
                        &path,
                        "BUSINESS_PROCESS_COMPARISON_LIMIT",
                        &messages::comparison_limit(self.lang, MAX_COMPARISONS),
                        self.lang,
                    ));
                }
            }
        }
    }
}

/// Проверяет поля узла независимо и собирает узел после проверки.
struct NodeCheck<'a> {
    id: BusinessProcessNodeId,
    lang: Lang,
    issues: &'a mut Vec<Issue>,
}

impl NodeCheck<'_> {
    /// Собирает узел, когда присутствуют все обязательные настройки.
    fn publish(&mut self, node: DraftNode) -> Option<PublishedNode> {
        let id = self.id;
        Some(match node {
            DraftNode::Start { next, .. } => PublishedNode::Start { id, next: next? },
            DraftNode::Condition {
                condition,
                on_true,
                on_false,
                ..
            } => {
                let condition = self
                    .required(condition, "condition")
                    .and_then(|condition| self.condition(condition, "condition"));
                PublishedNode::Condition {
                    id,
                    condition: condition?,
                    on_true: on_true?,
                    on_false: on_false?,
                }
            }
            DraftNode::MembershipClose { next, .. } => {
                PublishedNode::MembershipClose { id, next: next? }
            }
            DraftNode::MembershipExtend {
                days, reason, next, ..
            } => {
                let days = self.required(days, "days");
                let reason = self.text(reason, "reason", kotlin_trim);
                PublishedNode::MembershipExtend {
                    id,
                    days: days?,
                    reason: reason?,
                    next: next?,
                }
            }
            DraftNode::TaskCreate {
                title,
                description,
                due_in_days,
                assignee,
                next,
                ..
            } => {
                let title = self.text(title, "title", kotlin_trim);
                let description = self.required(description, "description");
                let assignee =
                    self.required(assignee, "assignee")
                        .and_then(|assignee| match assignee {
                            TaskAssignee::Unassigned => Some(TaskAssignee::Unassigned),
                            TaskAssignee::Issuer => Some(TaskAssignee::Issuer),
                            TaskAssignee::Employee { employee_id } => self
                                .required(employee_id, "assignee.employeeId")
                                .map(|employee_id| TaskAssignee::Employee { employee_id }),
                        });
                PublishedNode::TaskCreate {
                    id,
                    title: title?,
                    description: description?,
                    due_in_days,
                    assignee: assignee?,
                    next: next?,
                }
            }
            DraftNode::NotificationSend {
                title,
                text,
                recipient,
                next,
                ..
            } => {
                let recipient =
                    self.required(recipient, "recipient")
                        .and_then(|recipient| match recipient {
                            NotificationRecipient::Issuer => Some(NotificationRecipient::Issuer),
                            NotificationRecipient::Employee { employee_id } => self
                                .required(employee_id, "recipient.employeeId")
                                .map(|employee_id| NotificationRecipient::Employee { employee_id }),
                        });
                let title = self.text(title, "title", str::trim);
                let text = self.text(text, "text", str::trim);
                PublishedNode::NotificationSend {
                    id,
                    title: title?,
                    text: text?,
                    recipient: recipient?,
                    next: next?,
                }
            }
            DraftNode::EmailSend {
                subject,
                text,
                recipient,
                next,
                ..
            } => {
                let recipient =
                    self.required(recipient, "recipient")
                        .and_then(|recipient| match recipient {
                            EmailRecipient::ClientPrimaryEmail => {
                                Some(EmailRecipient::ClientPrimaryEmail)
                            }
                            EmailRecipient::Issuer => Some(EmailRecipient::Issuer),
                            EmailRecipient::Employee { employee_id } => self
                                .required(employee_id, "recipient.employeeId")
                                .map(|employee_id| EmailRecipient::Employee { employee_id }),
                        });
                if subject.iter().flatten().any(|fragment| {
                    matches!(fragment, TextFragment::Text { text } if text.chars().any(unsafe_header_char))
                }) {
                    self.problem("subject", "BUSINESS_PROCESS_EMAIL_SUBJECT", messages::EMAIL_SUBJECT_INVALID.get(self.lang));
                }
                let subject = self.text(subject, "subject", str::trim);
                let text = self.text(text, "text", str::trim);
                PublishedNode::EmailSend {
                    id,
                    subject: subject?,
                    text: text?,
                    recipient: recipient?,
                    next: next?,
                }
            }
            DraftNode::End { .. } => PublishedNode::End { id },
        })
    }

    /// Проверяет каждое сравнение и сохраняет индексы вложенных строк.
    fn condition(
        &mut self,
        condition: Condition<DraftComparison>,
        path: &str,
    ) -> Option<Condition<Comparison>> {
        match condition {
            Condition::All { ref conditions } | Condition::Any { ref conditions }
                if conditions.is_empty() =>
            {
                self.problem(
                    path,
                    "BUSINESS_PROCESS_CONDITION",
                    messages::CONDITION_GROUP_EMPTY.get(self.lang),
                );
                None
            }
            Condition::All { conditions } => self
                .group(conditions, path)
                .map(|conditions| Condition::All { conditions }),
            Condition::Any { conditions } => self
                .group(conditions, path)
                .map(|conditions| Condition::Any { conditions }),
            Condition::Compare { comparison } => {
                let path = format!("{path}.comparison");
                let field = self.required(comparison.field, &format!("{path}.field"));
                let operator = self.required(comparison.operator, &format!("{path}.operator"));
                let value = self.required(comparison.value, &format!("{path}.value"));
                if let Some(field) = field {
                    let message = messages::COMPARISON_INCOMPATIBLE.get(self.lang);
                    if operator
                        .is_some_and(|operator| !comparison_operators(field).contains(&operator))
                    {
                        self.problem(
                            &format!("{path}.operator"),
                            "BUSINESS_PROCESS_CONDITION",
                            message,
                        );
                    }
                    if value.is_some_and(|value| ValueType::from(field) != ValueType::from(value)) {
                        self.problem(
                            &format!("{path}.value"),
                            "BUSINESS_PROCESS_CONDITION",
                            message,
                        );
                    }
                }
                Some(Condition::Compare {
                    comparison: Comparison {
                        field: field?,
                        operator: operator?,
                        value: value?,
                    },
                })
            }
        }
    }

    /// Обходит все строки группы, даже когда одна строка незаполнена.
    fn group(
        &mut self,
        conditions: Vec<Condition<DraftComparison>>,
        path: &str,
    ) -> Option<Vec<Condition<Comparison>>> {
        let count = conditions.len();
        let children: Vec<_> = conditions
            .into_iter()
            .enumerate()
            .filter_map(|(index, condition)| {
                self.condition(condition, &format!("{path}.conditions[{index}]"))
            })
            .collect();
        (children.len() == count).then_some(children)
    }

    /// Запоминает незаполненное поле, продолжая проверку остальных полей.
    fn required<T>(&mut self, value: Option<T>, field: &str) -> Option<T> {
        if value.is_none() {
            self.problem(
                field,
                "BUSINESS_PROCESS_INCOMPLETE",
                &messages::field_required(self.lang, field),
            );
        }
        value
    }

    /// Требует непустой текст или подстановку.
    fn text(
        &mut self,
        value: Option<Vec<TextFragment>>,
        field: &str,
        trim: fn(&str) -> &str,
    ) -> Option<Vec<TextFragment>> {
        self.required(
            value.filter(|fragments| {
                fragments.iter().any(|fragment| match fragment {
                    TextFragment::Text { text } => !trim(text).is_empty(),
                    TextFragment::Field { .. } => true,
                })
            }),
            field,
        )
    }

    /// Добавляет проблему поля узла.
    fn problem(&mut self, path: &str, code: &str, message: &str) {
        self.issues
            .push(Issue::field(self.id, path, code, message, self.lang));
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

/// Сохраняет ключи выходов при обходе черновика без настроек узлов.
fn successors(node: &DraftNode) -> impl Iterator<Item = (Output, Option<BusinessProcessNodeId>)> {
    let edges = match *node {
        DraftNode::Start { next, .. }
        | DraftNode::MembershipClose { next, .. }
        | DraftNode::MembershipExtend { next, .. }
        | DraftNode::TaskCreate { next, .. }
        | DraftNode::NotificationSend { next, .. }
        | DraftNode::EmailSend { next, .. } => [Some((Output::Next, next)), None],
        DraftNode::Condition {
            on_true, on_false, ..
        } => [
            Some((Output::OnTrue, on_true)),
            Some((Output::OnFalse, on_false)),
        ],
        DraftNode::End { .. } => [None, None],
    };
    edges.into_iter().flatten()
}

/// Проверяет старт, выходы, достижимость и циклы независимо от настроек шагов.
fn check_graph(
    draft: &DraftDefinition,
    lang: Lang,
    issues: &mut Vec<Issue>,
) -> Option<BusinessProcessNodeId> {
    let starts: Vec<_> = draft
        .nodes
        .iter()
        .filter(|node| matches!(node, DraftNode::Start { .. }))
        .map(DraftNode::id)
        .collect();
    let start = match starts.as_slice() {
        [start] if draft.start_node_id == Some(*start) => Some(*start),
        [start] => {
            let message = match draft.start_node_id {
                Some(_) => messages::START_NODE_MISMATCH,
                None => messages::START_NODE_ID_REQUIRED,
            };
            issues.push(Issue::new(
                Target::Start {
                    node_id: Some(*start),
                },
                "BUSINESS_PROCESS_START",
                messages::node_message(
                    lang,
                    draft.start_node_id.unwrap_or(*start),
                    message.get(lang),
                ),
            ));
            None
        }
        [] => {
            issues.push(Issue::new(
                Target::Start { node_id: None },
                "BUSINESS_PROCESS_START",
                messages::START_NODE_REQUIRED.get(lang),
            ));
            None
        }
        [first, second, ..] => {
            let repair = if draft.start_node_id == Some(*second) {
                *first
            } else {
                *second
            };
            issues.push(Issue::new(
                Target::Start {
                    node_id: Some(repair),
                },
                "BUSINESS_PROCESS_START",
                messages::node_message(lang, repair, messages::MULTIPLE_START_NODES.get(lang)),
            ));
            None
        }
    };

    let start_ids: HashSet<_> = starts.into_iter().collect();
    let ids: HashSet<_> = draft.nodes.iter().map(DraftNode::id).collect();
    let mut edges = HashMap::new();
    for node in &draft.nodes {
        let id = node.id();
        let valid: Vec<_> = successors(node)
            .filter_map(|(output, target)| {
                let (code, message) = match target {
                    None => (
                        "BUSINESS_PROCESS_INCOMPLETE",
                        messages::field_required(lang, output.key()),
                    ),
                    Some(target) if start_ids.contains(&target) => (
                        "BUSINESS_PROCESS_START",
                        messages::TRANSITION_TO_START.get(lang).to_owned(),
                    ),
                    Some(target) if !ids.contains(&target) => (
                        "BUSINESS_PROCESS_TRANSITION",
                        messages::transition_target_missing(lang, target),
                    ),
                    Some(target) => return Some((output, target)),
                };
                issues.push(Issue::output(id, output, code, &message, lang));
                None
            })
            .collect();
        edges.entry(id).or_insert(valid);
    }

    let mut traversal = Traversal {
        edges: &edges,
        active: HashSet::new(),
        visited: HashSet::new(),
        lang,
        issues,
    };
    if let Some(start) = start {
        traversal.visit(start);
        for node in &draft.nodes {
            if !traversal.visited.contains(&node.id()) {
                traversal.issues.push(Issue::node(
                    node.id(),
                    "BUSINESS_PROCESS_UNREACHABLE",
                    messages::NODE_UNREACHABLE.get(lang),
                    lang,
                ));
            }
        }
    }
    for node in &draft.nodes {
        traversal.visit(node.id());
    }
    start
}

/// Отличает возврат в текущую ветку от схождения ранее проверенных веток.
struct Traversal<'a> {
    edges: &'a HashMap<BusinessProcessNodeId, Vec<(Output, BusinessProcessNodeId)>>,
    active: HashSet<BusinessProcessNodeId>,
    visited: HashSet<BusinessProcessNodeId>,
    lang: Lang,
    issues: &'a mut Vec<Issue>,
}

impl Traversal<'_> {
    /// Помечает посещённые узлы и выходы, замыкающие пути.
    fn visit(&mut self, id: BusinessProcessNodeId) {
        if !self.visited.insert(id) {
            return;
        }
        self.active.insert(id);
        let mut path = vec![(id, self.edges[&id].iter())];
        while let Some((id, edges)) = path.last_mut() {
            if let Some(&(output, target)) = edges.next() {
                if self.active.contains(&target) {
                    self.issues.push(Issue::output(
                        *id,
                        output,
                        "BUSINESS_PROCESS_CYCLE",
                        messages::NODE_IN_CYCLE.get(self.lang),
                        self.lang,
                    ));
                } else if self.visited.insert(target) {
                    self.active.insert(target);
                    path.push((target, self.edges[&target].iter()));
                }
            } else {
                self.active.remove(id);
                path.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests;
