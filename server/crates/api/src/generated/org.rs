// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Org`.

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

pub trait OrgApi: Send + Sync + 'static {
    fn attendance_control(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<AttendanceControlSettingsResponse, AppError>> + Send;
    fn attendance_control_update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateAttendanceControlSettingsRequest) -> impl Future<Output = Result<AttendanceControlSettingsResponse, AppError>> + Send;
    fn client_card(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<ClientCardSectionsResponse, AppError>> + Send;
    fn client_card_update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateClientCardSectionsRequest) -> impl Future<Output = Result<ClientCardSectionsResponse, AppError>> + Send;
    fn medical_certificates(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<MedicalCertificateSettingsResponse, AppError>> + Send;
    fn medical_certificates_update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateMedicalCertificateSettingsRequest) -> impl Future<Output = Result<MedicalCertificateSettingsResponse, AppError>> + Send;
    fn settings(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<OrgSettingsResponse, AppError>> + Send;
    fn settings_update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateOrgSettingsRequest) -> impl Future<Output = Result<OrgSettingsResponse, AppError>> + Send;
}

/// Маршруты [`OrgApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn org_routes<S: OrgApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/org/attendance-control",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.attendance_control(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/attendance-control/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.attendance_control_update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/client-card",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.client_card(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/client-card/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.client_card_update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/medical-certificates",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.medical_certificates(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/medical-certificates/update",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.medical_certificates_update(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/org/settings",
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
            "/api/org/settings/update",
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
}
