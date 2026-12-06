// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientImport`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientImportApi: Send + Sync + 'static {
    fn commit(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientImportCommitRequest) -> impl Future<Output = Result<ClientImportCommitResponse, AppError>> + Send;
    fn parse(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientImportParseRequest) -> impl Future<Output = Result<ClientImportParseResponse, AppError>> + Send;
}

/// Маршруты [`ClientImportApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_import_routes<S: ClientImportApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/clients/import/commit",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.commit(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/import/parse",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.parse(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
