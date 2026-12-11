//! Подстановки и разрешение получателей для предметных блоков.

use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, OrgEmailId};
use athletica_core::values::NonBlankName;
use i18n::business_processes::{
    EMAIL_ADDRESS_UNAVAILABLE, EMAIL_SUBJECT_INVALID, EMPLOYEE_RECIPIENT_UNAVAILABLE,
    UNLIMITED_SESSIONS, field_required,
};
use lettre::message::Mailbox;
use sqlx::PgConnection;

use crate::auth::{EMPLOYEE_ACTIVE_SQL, sign_up::valid_registration_email};
use crate::mail::{self, Email};
use crate::tasks::SystemTaskFields;

use super::context::MembershipContext;
use super::nodes::{EmailRecipient, NotificationRecipient, TaskAssignee, TextField, TextFragment};

/// Подставляет зарегистрированные значения в обычный текст.
pub fn render_text(context: &MembershipContext<'_>, fragments: &[TextFragment]) -> String {
    let mut rendered = String::new();
    for fragment in fragments {
        match fragment {
            TextFragment::Text { text } => rendered.push_str(text),
            TextFragment::Field { field } => match field {
                TextField::ClientName => rendered.push_str(&context.client_name),
                TextField::MembershipName => rendered.push_str(&context.membership.terms().name),
                TextField::RemainingSessions => match context.membership.terms().sessions_remaining
                {
                    Some(value) => rendered.push_str(&value.to_string()),
                    None => rendered.push_str(UNLIMITED_SESSIONS.get(context.actor.lang())),
                },
                TextField::MembershipEndDate => {
                    if let Some(end_date) = context.term_dates().1 {
                        rendered.push_str(&end_date.to_string());
                    }
                }
            },
        }
    }
    rendered
}

/// Разрешает назначение задачи. `None` соответствует явному выбору оставить её неназначенной.
pub async fn resolve_task_assignee(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    assignee: TaskAssignee,
) -> Result<Option<EmployeeId>, AppError> {
    let selected = match assignee {
        TaskAssignee::Unassigned => return Ok(None),
        TaskAssignee::Employee { employee_id } => Some(employee_id),
        TaskAssignee::Issuer => context.membership.terms().issued_by,
    };
    Ok(Some(employee_recipient(context, tx, selected).await?.0))
}

/// Готовит данные задачи из клиентского контекста и настроек блока.
pub async fn prepare_task(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    title: &[TextFragment],
    description: &[TextFragment],
    due_in_days: Option<u32>,
    assignee: TaskAssignee,
) -> Result<SystemTaskFields, AppError> {
    let title = NonBlankName::try_from(render_text(context, title)).map_err(|error| {
        if error.code() == "NAME_REQUIRED" {
            AppError::domain(
                "NAME_REQUIRED",
                field_required(context.actor.lang(), "title"),
            )
        } else {
            error
        }
    })?;
    Ok(SystemTaskFields {
        title,
        description: render_text(context, description),
        client_id: context.membership.terms().client_id,
        due_in_days,
        assignee_id: resolve_task_assignee(context, tx, assignee).await?,
    })
}

/// Разрешает получателя внутреннего уведомления на момент подготовки.
pub async fn resolve_notification_recipient(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    recipient: NotificationRecipient,
) -> Result<EmployeeId, AppError> {
    let selected = match recipient {
        NotificationRecipient::Employee { employee_id } => Some(employee_id),
        NotificationRecipient::Issuer => context.membership.terms().issued_by,
    };
    Ok(employee_recipient(context, tx, selected).await?.0)
}

/// Готовит адрес и обе версии письма для предпросмотра или последующей постановки в очередь.
pub async fn prepare_email(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    recipient: EmailRecipient,
    subject: &[TextFragment],
    text: &[TextFragment],
) -> Result<Email, AppError> {
    let address = match recipient {
        EmailRecipient::ClientPrimaryEmail => context.client_email.clone(),
        EmailRecipient::Employee { employee_id } => {
            Some(employee_recipient(context, tx, Some(employee_id)).await?.1)
        }
        EmailRecipient::Issuer => Some(
            employee_recipient(context, tx, context.membership.terms().issued_by)
                .await?
                .1,
        ),
    };
    let address = address.filter(|value| {
        !value.chars().any(unsafe_header_char)
            && valid_registration_email(value)
            && value.parse::<Mailbox>().is_ok()
    });
    let address = athletica_core::ensure_some!(
        address,
        "BUSINESS_PROCESS_EMAIL_ADDRESS",
        EMAIL_ADDRESS_UNAVAILABLE.get(context.actor.lang())
    );
    let subject = render_text(context, subject);
    athletica_core::ensure!(
        !subject.chars().any(unsafe_header_char),
        "BUSINESS_PROCESS_EMAIL_SUBJECT",
        EMAIL_SUBJECT_INVALID.get(context.actor.lang())
    );
    let text = render_text(context, text);
    let html = format!(
        "<div style=\"white-space: pre-wrap\">{}</div>",
        mail::html(&text)
    );
    Ok(Email {
        subject,
        text,
        html,
        to: vec![address],
    })
}

/// Готовит и ставит одно письмо в очередь организации в транзакции шага.
pub async fn enqueue_email(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    recipient: EmailRecipient,
    subject: &[TextFragment],
    text: &[TextFragment],
) -> Result<OrgEmailId, AppError> {
    let email = prepare_email(context, tx, recipient, subject, text).await?;
    mail::enqueue(tx, context.actor.org_id(), &email).await
}

/// Разделители строк и управляющие символы не допускаются в значениях заголовков.
pub(super) fn unsafe_header_char(value: char) -> bool {
    value.is_control() || matches!(value, '\u{2028}' | '\u{2029}')
}

/// Сотрудник с действующим доступом в организации процесса и логин его учётной записи.
async fn employee_recipient(
    context: &MembershipContext<'_>,
    tx: &mut PgConnection,
    id: Option<EmployeeId>,
) -> Result<(EmployeeId, String), AppError> {
    let error = || {
        AppError::domain(
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE",
            EMPLOYEE_RECIPIENT_UNAVAILABLE.get(context.actor.lang()),
        )
    };
    let id = id.ok_or_else(error)?;
    sqlx::query_as(&format!(
        "SELECT e.id, u.login FROM employees e
         JOIN users u ON u.id = e.user_id
         WHERE e.id = $1 AND e.org_id = $2 AND {EMPLOYEE_ACTIVE_SQL}"
    ))
    .bind(id)
    .bind(context.actor.org_id())
    .fetch_optional(tx)
    .await?
    .ok_or_else(error)
}

#[cfg(test)]
mod email_tests;
