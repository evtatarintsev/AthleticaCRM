// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Roles`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait RolesApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<RoleListResponse, AppError>> + Send;
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateRoleRequest) -> impl Future<Output = Result<RoleItem, AppError>> + Send;
    fn update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateRoleRequest) -> impl Future<Output = Result<RoleItem, AppError>> + Send;
}

/// Маршруты [`RolesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn roles_routes<S: RolesApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/employees/roles",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.list(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/employees/roles/create",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.create(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/employees/roles/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
