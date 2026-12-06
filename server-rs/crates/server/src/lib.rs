//! Библиотека сервера: общий HTTP-слой, реализации `XxxApi`, ручные маршруты, адаптеры провайдеров,
//! `AppState`, воркеры; `main.rs` — только корень сборки.

pub mod auth;
pub mod config;
pub mod http;
pub mod lang;
pub mod state;
pub mod test_hooks;

use std::sync::Arc;

use axum::Router;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;
use crate::test_hooks::test_hooks_routes;

/// Приложение: маршруты над состоянием [state] с ответами на ошибки и журналом запросов (ответы — на уровне
/// INFO, как `CallLogging` Kotlin).
pub fn app(state: Arc<AppState>) -> Router {
    let mut router = Router::new();
    if let Some(token) = &state.test_hooks_token {
        router = router.merge(test_hooks_routes(token.clone()));
    }
    http::with_error_handling(router.with_state(state))
        .layer(TraceLayer::new_for_http().on_response(DefaultOnResponse::new().level(Level::INFO)))
}
