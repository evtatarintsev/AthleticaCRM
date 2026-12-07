// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Auth`.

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

pub trait AuthApi: Send + Sync + 'static {
    /// Филиалы по логину и паролю; после 10 неверных паролей подряд за 15 минут — `LOGIN_TEMPORARILY_LOCKED`.
    fn branches(&self, call: &mut Call, body: AuthBranchesRequest) -> impl Future<Output = Result<AuthBranchesResponse, AppError>> + Send;
    fn confirm_email(&self, call: &mut Call, body: ConfirmEmailRequest) -> impl Future<Output = Result<ConfirmEmailResponse, AppError>> + Send;
    fn forgot_password(&self, call: &mut Call, body: ForgotPasswordRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    /// Вход; после 10 неверных паролей подряд за 15 минут — `LOGIN_TEMPORARILY_LOCKED` даже с верным паролем.
    fn login(&self, call: &mut Call, body: LoginRequest) -> impl Future<Output = Result<LoginResponse, AppError>> + Send;
    fn logout(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<(), AppError>> + Send;
    fn my_branches(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AuthBranchesResponse, AppError>> + Send;
    fn refresh_token(&self, call: &mut Call) -> impl Future<Output = Result<LoginResponse, AppError>> + Send;
    fn reset_password(&self, call: &mut Call, body: ResetPasswordRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn sessions(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<SessionListResponse, AppError>> + Send;
    fn sessions_terminate(&self, call: &mut Call, ctx: EmployeeCtx, body: TerminateSessionRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn sessions_terminate_others(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<(), AppError>> + Send;
    fn sign_up(&self, call: &mut Call, body: SignUpRequest) -> impl Future<Output = Result<LoginResponse, AppError>> + Send;
    fn switch_branch(&self, call: &mut Call, ctx: EmployeeCtx, body: SwitchBranchRequest) -> impl Future<Output = Result<LoginResponse, AppError>> + Send;
}

/// Маршруты [`AuthApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn auth_routes<S: AuthApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/auth/branches",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.branches(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/confirm-email",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.confirm_email(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/forgot-password",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    api.forgot_password(&mut call, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/auth/login",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.login(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/logout",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    api.logout(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/auth/my-branches",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.my_branches(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/refresh-token",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.refresh_token(&mut call).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/reset-password",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    api.reset_password(&mut call, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/auth/sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.sessions(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/sessions/terminate",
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
            "/api/auth/sessions/terminate-others",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    api.sessions_terminate_others(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/auth/sign-up",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.sign_up(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/auth/switch-branch",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.switch_branch(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
