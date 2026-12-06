// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Demo`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{post};
use crate::support::{self, Call};
use std::sync::Arc;

pub trait DemoApi: Send + Sync + 'static {
    fn logout(&self, call: &mut Call) -> impl Future<Output = Result<(), AppError>> + Send;
    fn start_job(&self, call: &mut Call) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`DemoApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn demo_routes<S: DemoApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/logout",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    api.logout(&mut call).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/jobs",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    api.start_job(&mut call).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::ACCEPTED))
                }
            }),
        )
}
