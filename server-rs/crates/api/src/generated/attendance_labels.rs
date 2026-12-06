// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `AttendanceLabels`.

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

pub trait AttendanceLabelsApi: Send + Sync + 'static {
    fn archive(&self, call: &mut Call, ctx: EmployeeCtx, body: AttendanceLabelRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateAttendanceLabelRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, include_archived: bool) -> impl Future<Output = Result<AttendanceLabelListResponse, AppError>> + Send;
    fn restore(&self, call: &mut Call, ctx: EmployeeCtx, body: AttendanceLabelRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn update(&self, call: &mut Call, ctx: EmployeeCtx, body: UpdateAttendanceLabelRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`AttendanceLabelsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn attendance_labels_routes<S: AttendanceLabelsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/attendance-labels/archive",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.archive(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/attendance-labels/create",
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
            "/api/attendance-labels/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AttendanceLabelsListQuery = support::query(&call)?;
                    let result = api.list(&mut call, ctx, query.include_archived.unwrap_or(false)).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/attendance-labels/restore",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.restore(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/attendance-labels/update",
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
struct AttendanceLabelsListQuery {
    #[serde(rename = "includeArchived", default)]
    include_archived: Option<bool>,
}
