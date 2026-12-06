// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Demo`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::http::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait DemoApi: Send + Sync + 'static {
    fn list_pets(&self, call: &mut Call) -> impl Future<Output = Result<Vec<Pet>, AppError>> + Send;
}

/// Маршруты [`DemoApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn demo_routes<S: DemoApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/pets",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.list_pets(&mut call).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
