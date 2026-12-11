// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `AdminPlatform`.

use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use athletica_core::ids::RawUuid;
use athletica_core::ids::UserId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait AdminPlatformApi: Send + Sync + 'static {
    fn stats(&self, call: &mut Call) -> impl Future<Output = Result<AdminStats, AppError>> + Send;
    fn organizations(&self, call: &mut Call, q: Option<String>, negative: Option<bool>) -> impl Future<Output = Result<Vec<AdminOrganization>, AppError>> + Send;
    fn organization(&self, call: &mut Call, org_id: OrgId) -> impl Future<Output = Result<AdminOrganization, AppError>> + Send;
    fn audit(&self, call: &mut Call, operator: Option<String>, org_id: Option<OrgId>, user: Option<String>, action: Option<AdminAction>, before: Option<RawUuid>) -> impl Future<Output = Result<Vec<AdminAuditEntry>, AppError>> + Send;
    fn preview_adjustment(&self, call: &mut Call, org_id: OrgId, direction: AdminDirection, body: AdminAdjustmentInput) -> impl Future<Output = Result<AdminAdjustment, AppError>> + Send;
    fn credit(&self, call: &mut Call, org_id: OrgId, body: AdminAdjustmentConfirmation) -> impl Future<Output = Result<AdminAdjustment, AppError>> + Send;
    fn debit(&self, call: &mut Call, org_id: OrgId, body: AdminAdjustmentConfirmation) -> impl Future<Output = Result<AdminAdjustment, AppError>> + Send;
    fn seed(&self, call: &mut Call, org_id: OrgId, body: AdminSeedInput) -> impl Future<Output = Result<AdminSeedResult, AppError>> + Send;
    fn user(&self, call: &mut Call, login: String) -> impl Future<Output = Result<AdminUser, AppError>> + Send;
    fn reset_password(&self, call: &mut Call, user_id: UserId, login: String, body: AdminPasswordInput) -> impl Future<Output = Result<(), AppError>> + Send;
    fn preview_retry(&self, call: &mut Call, body: AdminRetryInput) -> impl Future<Output = Result<AdminRetryPreview, AppError>> + Send;
    fn retry(&self, call: &mut Call, body: AdminRetryConfirmation) -> impl Future<Output = Result<AdminRetryResult, AppError>> + Send;
}

/// Маршруты [`AdminPlatformApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn admin_platform_routes<S: AdminPlatformApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/api/platform-admin/stats",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.stats(&mut call).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/organizations",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: AdminPlatformOrganizationsQuery = support::query(&call)?;
                    let result = api.organizations(&mut call, query.q, query.negative).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/organization",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: AdminPlatformOrganizationQuery = support::query(&call)?;
                    let result = api.organization(&mut call, query.org_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/audit",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: AdminPlatformAuditQuery = support::query(&call)?;
                    let result = api.audit(&mut call, query.operator, query.org_id, query.user, query.action, query.before).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/balance/preview",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let query: AdminPlatformPreviewAdjustmentQuery = support::query(&call)?;
                    let body = support::json(&call, body).await?;
                    let result = api.preview_adjustment(&mut call, query.org_id, query.direction, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/balance/credit",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let query: AdminPlatformCreditQuery = support::query(&call)?;
                    let body = support::json(&call, body).await?;
                    let result = api.credit(&mut call, query.org_id, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/balance/debit",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let query: AdminPlatformDebitQuery = support::query(&call)?;
                    let body = support::json(&call, body).await?;
                    let result = api.debit(&mut call, query.org_id, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/organization/seed",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let query: AdminPlatformSeedQuery = support::query(&call)?;
                    let body = support::json(&call, body).await?;
                    let result = api.seed(&mut call, query.org_id, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/user",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: AdminPlatformUserQuery = support::query(&call)?;
                    let result = api.user(&mut call, query.login).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/user/reset-password",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let query: AdminPlatformResetPasswordQuery = support::query(&call)?;
                    let body = support::json(&call, body).await?;
                    api.reset_password(&mut call, query.user_id, query.login, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/platform-admin/events/preview",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.preview_retry(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/platform-admin/events/retry",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.retry(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct AdminPlatformOrganizationsQuery {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    negative: Option<bool>,
}

#[derive(serde::Deserialize)]
struct AdminPlatformOrganizationQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
}

#[derive(serde::Deserialize)]
struct AdminPlatformAuditQuery {
    #[serde(default)]
    operator: Option<String>,
    #[serde(rename = "orgId", default)]
    org_id: Option<OrgId>,
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    action: Option<AdminAction>,
    #[serde(default)]
    before: Option<RawUuid>,
}

#[derive(serde::Deserialize)]
struct AdminPlatformPreviewAdjustmentQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    direction: AdminDirection,
}

#[derive(serde::Deserialize)]
struct AdminPlatformCreditQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
}

#[derive(serde::Deserialize)]
struct AdminPlatformDebitQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
}

#[derive(serde::Deserialize)]
struct AdminPlatformSeedQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
}

#[derive(serde::Deserialize)]
struct AdminPlatformUserQuery {
    login: String,
}

#[derive(serde::Deserialize)]
struct AdminPlatformResetPasswordQuery {
    #[serde(rename = "userId")]
    user_id: UserId,
    login: String,
}
