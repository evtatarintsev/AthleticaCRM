// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Branches`.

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

pub trait BranchesApi: Send + Sync + 'static {
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: BranchCreateRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn delete(&self, call: &mut Call, ctx: EmployeeCtx, body: DeleteBranchRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<BranchListResponse, AppError>> + Send;
    fn update(&self, call: &mut Call, ctx: EmployeeCtx, body: BranchUpdateRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`BranchesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn branches_routes<S: BranchesApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/branches/create",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.create(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/branches/delete",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.delete(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/branches/list",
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
            "/api/branches/update",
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
