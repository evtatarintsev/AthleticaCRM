// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Sessions`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::SessionId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait SessionsApi: Send + Sync + 'static {
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateSessionRequest) -> impl Future<Output = Result<SessionDetailResponse, AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: SessionId) -> impl Future<Output = Result<SessionDetailResponse, AppError>> + Send;
    fn set_employees(&self, call: &mut Call, ctx: EmployeeCtx, body: SetSessionEmployeesRequest) -> impl Future<Output = Result<SessionDetailResponse, AppError>> + Send;
    fn cancel(&self, call: &mut Call, ctx: EmployeeCtx, id: SessionId) -> impl Future<Output = Result<(), AppError>> + Send;
    fn reschedule(&self, call: &mut Call, ctx: EmployeeCtx, id: SessionId, body: RescheduleSessionRequest) -> impl Future<Output = Result<SessionDetailResponse, AppError>> + Send;
}

/// Маршруты [`SessionsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn sessions_routes<S: SessionsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/sessions/create",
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
            "/api/sessions/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: SessionsDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/set-employees",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.set_employees(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/{id}/cancel",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let path: SessionsCancelPath = support::path(&mut call).await?;
                    api.cancel(&mut call, ctx, path.id).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/sessions/{id}/reschedule",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let path: SessionsReschedulePath = support::path(&mut call).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.reschedule(&mut call, ctx, path.id, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct SessionsDetailQuery {
    id: SessionId,
}

#[derive(serde::Deserialize)]
struct SessionsCancelPath {
    id: SessionId,
}

#[derive(serde::Deserialize)]
struct SessionsReschedulePath {
    id: SessionId,
}
