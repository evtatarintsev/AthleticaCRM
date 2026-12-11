//! Фиксация окончательного отказа и рассылка ответственным сотрудникам.

use athletica_core::auth::Actor;
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessFailureId, BusinessProcessRunId, BusinessProcessStepId, EmployeeId, OrgId,
};
use athletica_core::permissions::UserPermission;
use i18n::{Text, business_processes as texts, memberships as membership_texts};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::{Postgres, Transaction};

use crate::auth::EMPLOYEE_ACTIVE_SQL;
use crate::notifications::{self, NotificationContent};
use crate::{org, roles};

/// Публичные причины берутся из словаря. Сообщения драйверов и неизвестных ошибок остаются в логах.
pub(super) fn public_error(error: &AppError) -> (&str, Text) {
    let code = error.code();
    let explanation = match error {
        AppError::Domain { .. } => match code {
            "BUSINESS_PROCESS_DEFINITION" => texts::EXECUTION_DEFINITION_INVALID,
            "BUSINESS_PROCESS_SOURCE_EVENT" => texts::EXECUTION_SOURCE_EVENT_INVALID,
            "BUSINESS_PROCESS_CONDITION" => texts::COMPARISON_INCOMPATIBLE,
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE" => texts::EMPLOYEE_RECIPIENT_UNAVAILABLE,
            "BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE" => {
                i18n::notifications::BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE
            }
            "BUSINESS_PROCESS_EMAIL_ADDRESS" => texts::EMAIL_ADDRESS_UNAVAILABLE,
            "BUSINESS_PROCESS_EMAIL_SUBJECT" => texts::EMAIL_SUBJECT_INVALID,
            "MEMBERSHIP_NOT_FOUND" => membership_texts::MEMBERSHIP_NOT_FOUND,
            "MEMBERSHIP_NOT_ACTIVE" => membership_texts::MEMBERSHIP_NOT_ACTIVE,
            "MEMBERSHIP_FINAL" => membership_texts::MEMBERSHIP_FINAL,
            "MEMBERSHIP_CHANGED_CONCURRENTLY" => membership_texts::MEMBERSHIP_CHANGED_CONCURRENTLY,
            "MEMBERSHIP_FROZEN" => membership_texts::MEMBERSHIP_EXTENSION_FROZEN,
            "EXTENSION_DATE_OUT_OF_RANGE" => {
                membership_texts::MEMBERSHIP_EXTENSION_DATE_OUT_OF_RANGE
            }
            "EXTENSION_REASON_REQUIRED" => membership_texts::MEMBERSHIP_EXTENSION_REASON_REQUIRED,
            "EXTENSION_NOT_LATER" => membership_texts::MEMBERSHIP_EXTENSION_NOT_LATER,
            "CLIENT_NOT_FOUND" => i18n::clients::CLIENT_NOT_FOUND,
            "NAME_REQUIRED" => texts::EXECUTION_TASK_TITLE_REQUIRED,
            "TASK_DUE_DATE_OUT_OF_RANGE" => i18n::tasks::TASK_DUE_DATE_OUT_OF_RANGE,
            "TASK_ALREADY_EXISTS" => i18n::tasks::TASK_ALREADY_EXISTS,
            "ORG_NOT_FOUND" => i18n::org::ORG_NOT_FOUND,
            _ => return ("INTERNAL_ERROR", texts::EXECUTION_TECHNICAL_FAILURE),
        },
        _ => texts::EXECUTION_TECHNICAL_FAILURE,
    };
    (code, explanation)
}

/// Завершает шаг и запуск под удерживаемой вызывающим блокировкой запуска. Причина уже записана в попытку.
pub(super) async fn finish(
    tx: &mut Transaction<'_, Postgres>,
    org_id: OrgId,
    run_id: BusinessProcessRunId,
    step_id: BusinessProcessStepId,
    (code, explanation): (&str, Text),
    now: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE business_process_steps SET state = 'FAILED', finished_at = $3, last_failure_id = $4
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(step_id)
    .bind(now.to_sqlx())
    .bind(BusinessProcessFailureId::generate())
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE business_process_runs
         SET state = 'FAILED', started_at = COALESCE(started_at, $3), finished_at = $3
         WHERE org_id = $1 AND id = $2",
    )
    .bind(org_id)
    .bind(run_id)
    .bind(now.to_sqlx())
    .execute(&mut **tx)
    .await?;

    // Как в EmployeeActor::has_permission: владелец, затем персональное решение, затем роли.
    let recipients: Vec<EmployeeId> = sqlx::query_scalar(&format!(
        "SELECT e.id FROM employees e
         WHERE e.org_id = $1 AND {EMPLOYEE_ACTIVE_SQL}
           AND (e.is_owner OR COALESCE(
               (SELECT overrides.is_granted FROM employee_permission_overrides overrides
                WHERE overrides.employee_id = e.id AND overrides.permission_key = $2),
               EXISTS (SELECT 1 FROM employee_roles er
                       JOIN roles r ON r.id = er.role_id AND r.org_id = e.org_id
                       JOIN role_permissions rp ON rp.role_id = r.id AND rp.permission_key = $2
                       WHERE er.employee_id = e.id)
           ))
         ORDER BY e.id FOR SHARE"
    ))
    .bind(org_id)
    .bind(roles::permission_key(
        UserPermission::CanManageBusinessProcesses,
    ))
    .fetch_all(&mut **tx)
    .await?;
    if !recipients.is_empty() {
        let system = org::system_ctx(tx, org_id).await?;
        let content = NotificationContent::BusinessProcessFailed {
            run_id,
            error_code: code.to_owned(),
            explanation_ru: explanation.ru.to_owned(),
            explanation_en: explanation.en.to_owned(),
        };
        notifications::send(Actor::System(&system), tx, &content, &recipients, now).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_error_uses_only_registered_messages() {
        let detail = "SMTP trace: username=private-user password=private-secret";
        let cases = [
            (
                AppError::Internal(anyhow::anyhow!(detail)),
                "INTERNAL_ERROR",
                texts::EXECUTION_TECHNICAL_FAILURE,
            ),
            (
                AppError::domain(detail, detail),
                "INTERNAL_ERROR",
                texts::EXECUTION_TECHNICAL_FAILURE,
            ),
            (
                AppError::domain("BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE", detail),
                "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE",
                texts::EMPLOYEE_RECIPIENT_UNAVAILABLE,
            ),
        ];
        for (error, code, explanation) in cases {
            let (actual_code, actual_explanation) = public_error(&error);
            assert_eq!(actual_code, code);
            assert_eq!(actual_explanation.ru, explanation.ru);
            assert_eq!(actual_explanation.en, explanation.en);
        }
    }
}
