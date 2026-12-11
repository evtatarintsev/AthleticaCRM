//! Запись платформенных действий отдельно от аудита организаций.

use std::sync::OnceLock;

use api::generated::models::{
    AdminAction, AdminAdjustment, AdminRetryResult, AdminSeedResult, AdminTargetKind,
};
use api::support::{Call, query};
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, RawUuid, UserId};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, types::Json};

/// Опознанный вызов изменяющей операции.
pub(super) struct Attempt {
    /// Проверенный логин оператора.
    pub operator: String,
    /// Действие, определённое по маршруту.
    pub action: AdminAction,
    /// Цель после разбора запроса и проверки цели в БД.
    pub target: OnceLock<Target>,
    /// Безопасный код причины из обработчика.
    pub reason: OnceLock<String>,
}

/// Цель действия. Невалидный запрос может не содержать пригодного идентификатора.
#[derive(Clone)]
pub(super) struct Target {
    kind: AdminTargetKind,
    org_id: Option<OrgId>,
    user_id: Option<UserId>,
    login: Option<String>,
    event_id: Option<RawUuid>,
}

impl Target {
    /// Цель, которую можно определить до разбора тела запроса.
    pub fn from_query(action: AdminAction, call: &Call) -> Self {
        /// Разбираются только поля цели, нужные для поиска отказа.
        #[derive(Default, Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Params {
            org_id: Option<OrgId>,
            user_id: Option<UserId>,
        }
        let params: Params = match query(call) {
            Ok(params) => params,
            Err(AppError::InvalidRequest(_)) => Params::default(),
            Err(_) => Params::default(),
        };
        match action {
            AdminAction::Credit | AdminAction::Debit | AdminAction::Seed => Self {
                kind: AdminTargetKind::Organization,
                org_id: params.org_id,
                user_id: None,
                login: None,
                event_id: None,
            },
            AdminAction::ResetPassword => Self::user(params.user_id, None),
            AdminAction::RetryFailed => Self::scope(AdminTargetKind::Unknown, None, None),
        }
    }

    /// Учётная запись CRM, логин которой подтверждён запросом к БД.
    pub fn user(user_id: Option<UserId>, login: Option<String>) -> Self {
        Self {
            kind: AdminTargetKind::User,
            org_id: None,
            user_id,
            login,
            event_id: None,
        }
    }

    /// Область возврата событий, включая дополнительный фильтр организации.
    pub fn scope(kind: AdminTargetKind, org_id: Option<OrgId>, event_id: Option<RawUuid>) -> Self {
        Self {
            kind,
            org_id,
            user_id: None,
            login: None,
            event_id,
        }
    }
}

/// Типизированные результаты, которые разрешено сохранять в журнале.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Detail<'a> {
    Adjustment(&'a AdminAdjustment),
    Demo(&'a AdminSeedResult),
    Retry(&'a AdminRetryResult),
}

/// Извлекает запись вызова из доверенного маршрутизатора.
pub(super) fn attempt(call: &Call) -> Result<&Attempt, AppError> {
    call.request
        .extensions
        .get::<std::sync::Arc<Attempt>>()
        .map(std::sync::Arc::as_ref)
        .ok_or(AppError::Unauthorized)
}

/// Записывает результат в транзакции операции или отказ после её отката.
pub(super) async fn write(
    conn: &mut PgConnection,
    attempt: &Attempt,
    target: &Target,
    now: Timestamp,
    reason: Option<&str>,
    detail: Option<Detail<'_>>,
    key: Option<RawUuid>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO platform_admin_audit
         (id, time, operator, action, target, org_id, user_id, login, event_id, reason, details, operation_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, COALESCE($11, '{}'::jsonb), $12)",
    )
    .bind(RawUuid::generate())
    .bind(now.to_sqlx())
    .bind(&attempt.operator)
    .bind(Json(attempt.action))
    .bind(Json(target.kind))
    .bind(target.org_id)
    .bind(target.user_id)
    .bind(target.login.as_deref())
    .bind(target.event_id)
    .bind(reason)
    .bind(detail.map(Json))
    .bind(key)
    .execute(conn)
    .await?;
    Ok(())
}
