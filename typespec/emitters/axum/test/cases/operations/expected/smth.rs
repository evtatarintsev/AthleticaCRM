// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Smth`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait SmthApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, limit: Option<i32>) -> impl Future<Output = Result<Vec<Good>, AppError>> + Send;
}

/// Маршруты [`SmthApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn smth_routes<S: SmthApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/goods",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: SmthListQuery = support::query(&call)?;
                    let result = api.list(&mut call, query.limit).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct SmthListQuery {
    #[serde(default)]
    limit: Option<i32>,
}
