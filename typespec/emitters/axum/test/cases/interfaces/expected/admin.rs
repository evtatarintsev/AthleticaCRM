// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Admin`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait AdminApi: Send + Sync + 'static {
    fn reset(&self, call: &mut Call) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`AdminApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn admin_routes<S: AdminApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/admin/reset",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    api.reset(&mut call).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
}
