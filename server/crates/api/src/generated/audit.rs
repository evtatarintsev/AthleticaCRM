// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Audit`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::UserId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait AuditApi: Send + Sync + 'static {
    fn log(&self, call: &mut Call, ctx: EmployeeCtx, page: i32, page_size: i32, action_type: Option<String>, user_id: Option<UserId>, entity_type: Option<String>, from: Option<String>, to: Option<String>) -> impl Future<Output = Result<AuditLogListResponse, AppError>> + Send;
    fn log_users(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AuditLogUsersResponse, AppError>> + Send;
}

/// Маршруты [`AuditApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn audit_routes<S: AuditApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/audit/log",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AuditLogQuery = support::query(&call)?;
                    let result = api.log(&mut call, ctx, query.page.unwrap_or(0), query.page_size.unwrap_or(50), query.action_type, query.user_id, query.entity_type, query.from, query.to).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/audit/log/users",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.log_users(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct AuditLogQuery {
    #[serde(default)]
    page: Option<i32>,
    #[serde(rename = "pageSize", default)]
    page_size: Option<i32>,
    #[serde(rename = "actionType", default)]
    action_type: Option<String>,
    #[serde(rename = "userId", default)]
    user_id: Option<UserId>,
    #[serde(rename = "entityType", default)]
    entity_type: Option<String>,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
}
