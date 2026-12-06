// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientApp`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::ClientAccountCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use athletica_core::ids::OrgId;
use athletica_core::time::LocalDate;
use axum::Router;
use axum::extract::Multipart;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientAppApi: Send + Sync + 'static {
    fn absence_notices_cancel(&self, call: &mut Call, ctx: ClientAccountCtx, body: ClientAppAbsenceNoticeRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn absence_notices_create(&self, call: &mut Call, ctx: ClientAccountCtx, body: ClientAppAbsenceNoticeRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn balance(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId) -> impl Future<Output = Result<ClientAppBalanceResponse, AppError>> + Send;
    fn connect(&self, call: &mut Call, ctx: ClientAccountCtx, body: ClientAppInvitationRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn home(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId) -> impl Future<Output = Result<ClientAppHomeResponse, AppError>> + Send;
    fn invitations(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<ClientAppInvitationsResponse, AppError>> + Send;
    fn medical_certificate(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId) -> impl Future<Output = Result<ClientAppMedicalCertificateResponse, AppError>> + Send;
    fn medical_certificate_upload(&self, call: &mut Call, ctx: ClientAccountCtx, body: Multipart) -> impl Future<Output = Result<(), AppError>> + Send;
    fn memberships(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId) -> impl Future<Output = Result<ClientAppMembershipsResponse, AppError>> + Send;
    fn not_me(&self, call: &mut Call, ctx: ClientAccountCtx, body: ClientAppInvitationRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn privacy_policy(&self, call: &mut Call) -> impl Future<Output = Result<ClientAppDocumentResponse, AppError>> + Send;
    fn profiles(&self, call: &mut Call, ctx: ClientAccountCtx) -> impl Future<Output = Result<ClientAppProfilesResponse, AppError>> + Send;
    fn schedule(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId, week_of: Option<LocalDate>) -> impl Future<Output = Result<ClientAppScheduleResponse, AppError>> + Send;
    fn visits(&self, call: &mut Call, ctx: ClientAccountCtx, org_id: OrgId, client_id: ClientId, month_of: Option<LocalDate>) -> impl Future<Output = Result<ClientAppVisitsResponse, AppError>> + Send;
}

/// Маршруты [`ClientAppApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_app_routes<S: ClientAppApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/client-app/absence-notices/cancel",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.absence_notices_cancel(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/absence-notices/create",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.absence_notices_create(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/balance",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppBalanceQuery = support::query(&call)?;
                    let result = api.balance(&mut call, ctx, query.org_id, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/connect",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.connect(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/home",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppHomeQuery = support::query(&call)?;
                    let result = api.home(&mut call, ctx, query.org_id, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/invitations",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let result = api.invitations(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/medical-certificate",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppMedicalCertificateQuery = support::query(&call)?;
                    let result = api.medical_certificate(&mut call, ctx, query.org_id, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/medical-certificate/upload",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::multipart(&call, body).await?;
                    api.medical_certificate_upload(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/memberships",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppMembershipsQuery = support::query(&call)?;
                    let result = api.memberships(&mut call, ctx, query.org_id, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/not-me",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.not_me(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/client-app/privacy-policy",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.privacy_policy(&mut call).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/profiles",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let result = api.profiles(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/schedule",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppScheduleQuery = support::query(&call)?;
                    let result = api.schedule(&mut call, ctx, query.org_id, query.client_id, query.week_of).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/client-app/visits",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client_account(&call.request).await?;
                    let query: ClientAppVisitsQuery = support::query(&call)?;
                    let result = api.visits(&mut call, ctx, query.org_id, query.client_id, query.month_of).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct ClientAppBalanceQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct ClientAppHomeQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct ClientAppMedicalCertificateQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct ClientAppMembershipsQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct ClientAppScheduleQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
    #[serde(rename = "weekOf", default)]
    week_of: Option<LocalDate>,
}

#[derive(serde::Deserialize)]
struct ClientAppVisitsQuery {
    #[serde(rename = "orgId")]
    org_id: OrgId,
    #[serde(rename = "clientId")]
    client_id: ClientId,
    #[serde(rename = "monthOf", default)]
    month_of: Option<LocalDate>,
}
