// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Crm`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Multipart;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use jiff::civil::Date;
use std::sync::Arc;
use super::models::*;

pub trait CrmApi: Send + Sync + 'static {
    fn events(&self, call: &mut Call, filter: Option<Filter>, since: Option<Date>) -> impl Future<Output = Result<Vec<Event>, AppError>> + Send;
    fn add_event(&self, call: &mut Call, body: Event) -> impl Future<Output = Result<Event, AppError>> + Send;
    fn change(&self, call: &mut Call, body: Change) -> impl Future<Output = Result<(), AppError>> + Send;
    fn export(&self, call: &mut Call) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
    fn report(&self, call: &mut Call) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
    fn upload(&self, call: &mut Call, body: Multipart) -> impl Future<Output = Result<Event, AppError>> + Send;
}

/// Маршруты [`CrmApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn crm_routes<S: CrmApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/api/events",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: CrmEventsQuery = support::query(&call)?;
                    let result = api.events(&mut call, query.filter, query.since).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            })
            .post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    let result = api.add_event(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::CREATED, &result))
                }
            }),
        )
        .route(
            "/api/change",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::json(&call, body).await?;
                    api.change(&mut call, body).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
        .route(
            "/api/export",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.export(&mut call).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, Some("application/octet-stream"), result))
                }
            }),
        )
        .route(
            "/api/report",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.report(&mut call).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, None, result))
                }
            }),
        )
        .route(
            "/api/upload",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let body = support::multipart(&call, body).await?;
                    let result = api.upload(&mut call, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct CrmEventsQuery {
    #[serde(default)]
    filter: Option<Filter>,
    #[serde(default)]
    since: Option<Date>,
}
