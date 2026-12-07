// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ScheduleWidgets`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ScheduleWidgetId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ScheduleWidgetsApi: Send + Sync + 'static {
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateScheduleWidgetRequest) -> impl Future<Output = Result<ScheduleWidgetDetailResponse, AppError>> + Send;
    fn delete(&self, call: &mut Call, ctx: EmployeeCtx, body: ScheduleWidgetIdRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: ScheduleWidgetId) -> impl Future<Output = Result<ScheduleWidgetDetailResponse, AppError>> + Send;
    fn edit(&self, call: &mut Call, ctx: EmployeeCtx, body: EditScheduleWidgetRequest) -> impl Future<Output = Result<ScheduleWidgetDetailResponse, AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<ScheduleWidgetListResponse, AppError>> + Send;
    fn regenerate_key(&self, call: &mut Call, ctx: EmployeeCtx, body: ScheduleWidgetIdRequest) -> impl Future<Output = Result<ScheduleWidgetDetailResponse, AppError>> + Send;
}

/// Маршруты [`ScheduleWidgetsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn schedule_widgets_routes<S: ScheduleWidgetsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/schedule-widgets/create",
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
            "/api/schedule-widgets/delete",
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
            "/api/schedule-widgets/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: ScheduleWidgetsDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/schedule-widgets/edit",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.edit(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/schedule-widgets/list",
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
            "/api/schedule-widgets/regenerate-key",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.regenerate_key(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct ScheduleWidgetsDetailQuery {
    id: ScheduleWidgetId,
}
