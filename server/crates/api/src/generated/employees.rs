// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Employees`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::EmployeeId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait EmployeesApi: Send + Sync + 'static {
    fn block(&self, call: &mut Call, ctx: EmployeeCtx, body: BlockEmployeeRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateEmployeeRequest) -> impl Future<Output = Result<EmployeeListItem, AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: EmployeeId) -> impl Future<Output = Result<EmployeeDetailResponse, AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<EmployeeListResponse, AppError>> + Send;
    fn send_access(&self, call: &mut Call, ctx: EmployeeCtx, body: SendEmployeeAccessRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn sessions(&self, call: &mut Call, ctx: EmployeeCtx, employee_id: EmployeeId) -> impl Future<Output = Result<SessionListResponse, AppError>> + Send;
    fn sessions_terminate(&self, call: &mut Call, ctx: EmployeeCtx, body: TerminateEmployeeSessionRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn unblock(&self, call: &mut Call, ctx: EmployeeCtx, body: UnblockEmployeeRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateEmployeeRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`EmployeesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn employees_routes<S: EmployeesApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/employees/block",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.block(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/employees/create",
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
            "/api/employees/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: EmployeesDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/employees/list",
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
            "/api/employees/send-access",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.send_access(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/employees/sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: EmployeesSessionsQuery = support::query(&call)?;
                    let result = api.sessions(&mut call, ctx, query.employee_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/employees/sessions/terminate",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.sessions_terminate(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/employees/unblock",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.unblock(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/employees/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct EmployeesDetailQuery {
    id: EmployeeId,
}

#[derive(serde::Deserialize)]
struct EmployeesSessionsQuery {
    #[serde(rename = "employeeId")]
    employee_id: EmployeeId,
}
