//! Предпросмотр графа на виртуальном состоянии абонемента.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{BusinessProcessNodeId, ClientId, EmployeeId, MembershipId};
use jiff::{Timestamp, civil::Date};
use sqlx::PgConnection;

use crate::memberships::Membership;
use crate::{org, tasks};

use super::DraftDefinition;
use super::context::MembershipContext;
use super::evaluation::{EvaluatedComparison, explain};
use super::nodes::PublishedNode;
use super::preparation::{
    prepare_email, prepare_task, render_text, resolve_notification_recipient,
};
use super::validation::prepare_execution;

/// Посещённый узел и его результат в прогнозируемом пути.
#[derive(Debug, PartialEq, Eq)]
pub struct PreviewStep {
    /// Идентификатор узла графа.
    pub node_id: BusinessProcessNodeId,
    /// Выбранная ветка или подготовленный эффект.
    pub outcome: PreviewOutcome,
}

/// Параметры, рассчитанные для узла по выбранному примеру.
#[derive(Debug, PartialEq, Eq)]
pub enum PreviewOutcome {
    /// Начало цепочки.
    Start,
    /// Результат условия.
    Condition {
        /// Истинность условия.
        matched: bool,
        /// Пояснения сравнений в контексте этого шага.
        comparisons: Vec<EvaluatedComparison>,
    },
    /// Планируемое закрытие абонемента.
    MembershipClose {
        /// Дата закрытия по календарю организации.
        closed_on: Date,
    },
    /// Планируемое продление абонемента.
    MembershipExtend {
        /// Новая дата окончания.
        end_date: Date,
        /// Подготовленная причина продления.
        reason: String,
    },
    /// Планируемое создание задачи.
    TaskCreate {
        /// Привязанный клиент.
        client_id: ClientId,
        /// Подготовленный заголовок.
        title: String,
        /// Подготовленное описание.
        description: String,
        /// Момент срока в календаре организации.
        due_date: Option<Timestamp>,
        /// Исполнитель, если задача назначена.
        assignee_id: Option<EmployeeId>,
    },
    /// Планируемая отправка внутреннего уведомления.
    NotificationSend {
        /// Получатель.
        employee_id: EmployeeId,
        /// Подготовленный заголовок.
        title: String,
        /// Подготовленный текст.
        text: String,
    },
    /// Планируемая отправка email.
    EmailSend {
        /// Адреса из подготовленного письма.
        to: Vec<String>,
        /// Подготовленная тема.
        subject: String,
        /// Подготовленный текст письма.
        text: String,
    },
    /// Завершение цепочки.
    End,
}

/// Строит путь по [draft] на примере [membership_id] из организации [ctx] в момент [now].
/// Запрашивает только чтение из БД и применяет предметные переходы к снимку в памяти.
pub async fn preview(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    draft: &DraftDefinition,
    membership_id: MembershipId,
    now: Timestamp,
) -> Result<Vec<PreviewStep>, AppError> {
    let definition = prepare_execution(ctx, conn, draft, false).await?;

    let actor = Actor::Employee(ctx);
    let today = org::today_of(actor, conn, now).await?;
    let mut context = MembershipContext::snapshot(actor, conn, membership_id, today).await?;
    let mut path = Vec::new();
    let mut node_id = definition.start_node_id;
    loop {
        let node = definition
            .nodes
            .iter()
            .find(|node| node.id() == node_id)
            .ok_or_else(|| anyhow::anyhow!("Проверенный граф не содержит узел {node_id}"))?;
        let (next, outcome) = match node {
            PublishedNode::Start { next, .. } => (*next, PreviewOutcome::Start),
            PublishedNode::Condition {
                condition,
                on_true,
                on_false,
                ..
            } => {
                let (matched, comparisons) = explain(&context, condition)?;
                let next = if matched { *on_true } else { *on_false };
                (
                    next,
                    PreviewOutcome::Condition {
                        matched,
                        comparisons,
                    },
                )
            }
            PublishedNode::MembershipClose { next, .. } => {
                let closed = context
                    .membership
                    .preview_business_process_close(actor, today)?;
                let closed_on = closed.closed_on;
                context.membership = Membership::Closed(closed);
                (*next, PreviewOutcome::MembershipClose { closed_on })
            }
            PublishedNode::MembershipExtend {
                next, days, reason, ..
            } => {
                let reason = render_text(&context, reason);
                let (extended, reason) = context
                    .membership
                    .preview_business_process_extension(actor, *days, &reason, today)?;
                let end_date = extended.end_date;
                context.membership = Membership::Active(extended);
                (
                    *next,
                    PreviewOutcome::MembershipExtend {
                        end_date,
                        reason: reason.into(),
                    },
                )
            }
            PublishedNode::TaskCreate {
                next,
                title,
                description,
                due_in_days,
                assignee,
                ..
            } => {
                let fields =
                    prepare_task(&context, conn, title, description, *due_in_days, *assignee)
                        .await?;
                let due_date =
                    tasks::system_task_due_date(actor, conn, now, fields.due_in_days).await?;
                (
                    *next,
                    PreviewOutcome::TaskCreate {
                        client_id: fields.client_id,
                        title: fields.title.into(),
                        description: fields.description,
                        due_date,
                        assignee_id: fields.assignee_id,
                    },
                )
            }
            PublishedNode::NotificationSend {
                next,
                recipient,
                title,
                text,
                ..
            } => (
                *next,
                PreviewOutcome::NotificationSend {
                    employee_id: resolve_notification_recipient(&context, conn, *recipient).await?,
                    title: render_text(&context, title),
                    text: render_text(&context, text),
                },
            ),
            PublishedNode::EmailSend {
                next,
                recipient,
                subject,
                text,
                ..
            } => {
                let email = prepare_email(&context, conn, *recipient, subject, text).await?;
                (
                    *next,
                    PreviewOutcome::EmailSend {
                        to: email.to,
                        subject: email.subject,
                        text: email.text,
                    },
                )
            }
            PublishedNode::End { .. } => {
                path.push(PreviewStep {
                    node_id,
                    outcome: PreviewOutcome::End,
                });
                return Ok(path);
            }
        };
        path.push(PreviewStep { node_id, outcome });
        node_id = next;
    }
}

#[cfg(test)]
mod tests;
