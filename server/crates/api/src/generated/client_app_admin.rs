// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientAppAdmin`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientAppAdminApi: Send + Sync + 'static {
    fn bulk_invite(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientAppBulkInviteRequest) -> impl Future<Output = Result<ClientAppBulkInviteResponse, AppError>> + Send;
    fn client(&self, call: &mut Call, ctx: EmployeeCtx, client_id: ClientId) -> impl Future<Output = Result<ClientAppClientAccessResponse, AppError>> + Send;
    fn disable(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientAppPhoneRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn invite(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientAppClientRequest) -> impl Future<Output = Result<ClientAppInviteResponse, AppError>> + Send;
    fn invite_preview(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientAppBulkInviteRequest) -> impl Future<Output = Result<ClientAppInvitePreviewResponse, AppError>> + Send;
    fn remind(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientAppPhoneRequest) -> impl Future<Output = Result<ClientAppInviteResponse, AppError>> + Send;
    fn set_enabled(&self, call: &mut Call, ctx: EmployeeCtx, body: SetClientAppEnabledRequest) -> impl Future<Output = Result<ClientAppSettingsResponse, AppError>> + Send;
    fn settings(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<ClientAppSettingsResponse, AppError>> + Send;
}

/// Маршруты [`ClientAppAdminApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_app_admin_routes<S: ClientAppAdminApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/client-app-admin/bulk-invite",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.bulk_invite(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/client",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: ClientAppAdminClientQuery = support::query(&call)?;
                    let result = api.client(&mut call, ctx, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/disable",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.disable(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app-admin/invite",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.invite(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/invite-preview",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.invite_preview(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/remind",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.remind(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/set-enabled",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.set_enabled(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app-admin/settings",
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
}

#[derive(serde::Deserialize)]
struct ClientAppAdminClientQuery {
    #[serde(rename = "clientId")]
    client_id: ClientId,
}
