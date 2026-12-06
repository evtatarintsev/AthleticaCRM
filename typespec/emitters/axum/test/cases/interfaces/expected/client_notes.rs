// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientNotes`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientNotesApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call) -> impl Future<Output = Result<Vec<Note>, AppError>> + Send;
}

/// Маршруты [`ClientNotesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_notes_routes<S: ClientNotesApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/notes",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.list(&mut call).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}
