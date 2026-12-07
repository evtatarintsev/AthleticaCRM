// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Reports`.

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

pub trait ReportsApi: Send + Sync + 'static {
    fn table(&self, call: &mut Call, ctx: EmployeeCtx, body: ReportFilter) -> impl Future<Output = Result<ReportsTableResponse, AppError>> + Send;
    fn table_export(&self, call: &mut Call, ctx: EmployeeCtx, body: ReportsTableExportRequest) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
}

/// Маршруты [`ReportsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn reports_routes<S: ReportsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/reports/table",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.table(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/reports/table/export",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.table_export(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, None, result))
                }
            }),
        )
}
