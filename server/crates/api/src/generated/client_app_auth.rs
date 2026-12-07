// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientAppAuth`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::ClientAccountCtx;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientAppAuthApi: Send + Sync + 'static {
    fn account_delete(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<(), AppError>> + Send;
    fn login(&self, call: &mut Call, body: ClientAppLoginRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn logout(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<(), AppError>> + Send;
    fn mobile_login(&self, call: &mut Call, body: ClientAppLoginRequest) -> impl Future<Output = Result<ClientAppTokensResponse, AppError>> + Send;
    fn mobile_refresh(&self, call: &mut Call, body: ClientAppRefreshRequest) -> impl Future<Output = Result<ClientAppTokensResponse, AppError>> + Send;
    fn refresh(&self, call: &mut Call) -> impl Future<Output = Result<(), AppError>> + Send;
    fn request_call(&self, call: &mut Call, body: ClientAppRequestCallRequest) -> impl Future<Output = Result<ClientAppRequestCallResponse, AppError>> + Send;
    fn request_code(&self, call: &mut Call, body: ClientAppRequestCodeRequest) -> impl Future<Output = Result<ClientAppRequestCodeResponse, AppError>> + Send;
    fn sessions(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<ClientAppSessionsResponse, AppError>> + Send;
    fn sessions_terminate(&self, call: &mut Call, ctx: ClientAccountCtx, body: ClientAppTerminateSessionRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn sessions_terminate_others(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`ClientAppAuthApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_app_auth_routes<S: ClientAppAuthApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/client-app/account/delete",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    api.account_delete(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/auth/login",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    api.login(&mut call, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/auth/logout",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    api.logout(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/auth/mobile/login",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.mobile_login(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/auth/mobile/refresh",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.mobile_refresh(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/auth/refresh",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    api.refresh(&mut call).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/auth/request-call",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.request_call(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/auth/request-code",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.request_code(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let result = api.sessions(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/sessions/terminate",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.sessions_terminate(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/sessions/terminate-others",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    api.sessions_terminate_others(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}
