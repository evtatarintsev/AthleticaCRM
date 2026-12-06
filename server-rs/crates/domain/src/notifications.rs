//! Уведомления сотрудникам — запись нового уведомления (`Notifications.new(...).save()`, `DbNotification.save`).
//!
//! Пока только [`GroupScheduleChanged`]; читает их пока Kotlin (`NotificationsApi`), поэтому `notifications.content` пишется в форме kotlinx `NotificationContent` с дискриминатором `kind`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{EmployeeId, GroupId};
use athletica_core::time::LocalDate;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::Serialize;
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

/// Изменено расписание группы — `GroupScheduleChanged`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename = "group_schedule_changed",
    rename_all = "camelCase"
)]
pub struct GroupScheduleChanged {
    /// Группа, расписание которой изменено.
    pub group_id: GroupId,
    /// Название группы на момент изменения.
    pub group_name: String,
    /// Дата, с которой действует новое расписание.
    pub effective_from: LocalDate,
    /// Имя сотрудника, изменившего расписание.
    pub changed_by_name: String,
}

/// Записывает уведомление [content] организации [ctx] в момент [now] для получателей [recipients];
/// без получателей ничего не пишет (`DbNotification.save`).
pub async fn send(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    content: &GroupScheduleChanged,
    recipients: &[EmployeeId],
    now: Timestamp,
) -> Result<(), AppError> {
    if recipients.is_empty() {
        return Ok(());
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO notifications (id, org_id, content, created_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(Json(content))
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO notification_recipients (notification_id, employee_id)
         SELECT $1, e FROM unnest($2::uuid[]) AS e",
    )
    .bind(id)
    .bind(recipients.iter().map(|it| it.0).collect::<Vec<Uuid>>())
    .execute(tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn content_is_kotlin_notification_content() {
        let group_id = GroupId::generate();
        let content = GroupScheduleChanged {
            group_id,
            group_name: "Мини".into(),
            effective_from: LocalDate(date(2026, 12, 7)),
            changed_by_name: "Анна".into(),
        };
        assert_eq!(
            serde_json::to_value(&content).unwrap(),
            serde_json::json!({
                "kind": "group_schedule_changed",
                "groupId": group_id,
                "groupName": "Мини",
                "effectiveFrom": "2026-12-07",
                "changedByName": "Анна",
            })
        );
    }
}
