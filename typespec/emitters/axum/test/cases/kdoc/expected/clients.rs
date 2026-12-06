// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Client operations.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

/// Client operations.
pub trait ClientsApi: Send + Sync + 'static {
    /// Lists active clients.
    fn list(&self, call: &mut Call, level: Option<Level>) -> impl Future<Output = Result<Vec<Client>, AppError>> + Send;
}

/// Маршруты [`ClientsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn clients_routes<S: ClientsApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/clients",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: ClientsListQuery = support::query(&call)?;
                    let result = api.list(&mut call, query.level).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct ClientsListQuery {
    #[serde(default)]
    level: Option<Level>,
}
