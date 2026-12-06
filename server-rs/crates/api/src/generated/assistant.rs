// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Assistant`.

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

pub trait AssistantApi: Send + Sync + 'static {
    fn dialogs_create(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AssistantDialogResponse, AppError>> + Send;
    fn dialogs_current(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AssistantDialogResponse, AppError>> + Send;
    fn drafts_confirm(&self, call: &mut Call, ctx: EmployeeCtx, body: AssistantConfirmRequest) -> impl Future<Output = Result<AssistantConfirmResponse, AppError>> + Send;
    fn imports_confirm(&self, call: &mut Call, ctx: EmployeeCtx, body: AssistantImportConfirmRequest) -> impl Future<Output = Result<AssistantImportConfirmResponse, AppError>> + Send;
    fn messages_send(&self, call: &mut Call, ctx: EmployeeCtx, body: AssistantSendRequest) -> impl Future<Output = Result<AssistantDialogResponse, AppError>> + Send;
    fn settings(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AssistantSettingsResponse, AppError>> + Send;
    fn settings_update(&self, call: &mut Call, ctx: EmployeeCtx, body: AssistantSettingsRequest) -> impl Future<Output = Result<AssistantSettingsResponse, AppError>> + Send;
    fn status(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AssistantStatusResponse, AppError>> + Send;
}

/// Маршруты [`AssistantApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn assistant_routes<S: AssistantApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/assistant/dialogs/create",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.dialogs_create(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/dialogs/current",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.dialogs_current(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/drafts/confirm",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.drafts_confirm(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/imports/confirm",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.imports_confirm(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/messages/send",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.messages_send(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/settings",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.settings(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/settings/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.settings_update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/assistant/status",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.status(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
