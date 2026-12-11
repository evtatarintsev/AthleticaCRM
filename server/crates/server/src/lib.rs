//! Библиотека сервера: общий HTTP-слой, реализации `XxxApi`, ручные маршруты, адаптеры провайдеров,
//! `AppState`, воркеры, CLI; `main.rs` — только корень сборки.

pub mod assistant;
pub mod attendance;
pub mod auth;
mod business_processes;
#[cfg(test)]
mod candidate_scenarios;
pub mod cash_accounts;
pub mod channels;
pub mod cli;
pub mod client_app;
pub mod client_app_auth;
pub mod client_import;
pub mod clients;
pub mod config;
pub mod demo;
pub mod export;
pub mod finance;
pub mod groups;
pub mod help;
pub mod http;
pub mod lang;
pub mod memberships;
pub mod messaging;
pub mod org;
pub mod org_balance;
pub mod payments;
pub mod platform_admin;
pub mod refdata;
pub mod reports;
pub mod sales;
pub mod sessions;
pub mod smsaero;
pub mod smsru;
pub mod smtp;
pub mod state;
pub mod storage;
pub mod tariffs;
pub mod tasks;
pub mod telegram;
pub mod telegram_gateway;
pub mod test_hooks;
pub mod uploads;
pub mod widgets;
pub mod workers;
pub mod yookassa;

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
    let router = router
        .with_state(state.clone())
        .merge(refdata::routes(&state))
        .merge(org::routes(&state))
        .merge(uploads::routes(&state))
        .merge(clients::routes(&state))
        .merge(groups::routes(&state))
        .merge(sessions::routes(&state))
        .merge(attendance::routes(&state))
        .merge(client_import::routes(&state))
        .merge(widgets::routes(&state))
        .merge(tariffs::routes(&state))
        .merge(memberships::routes(&state))
        .merge(business_processes::routes(&state))
        .merge(sales::routes(&state))
        .merge(finance::routes(&state))
        .merge(cash_accounts::routes(&state))
        .merge(org_balance::routes(&state))
        .merge(reports::routes(&state))
        .merge(payments::routes(&state))
        .merge(channels::routes(&state))
        .merge(messaging::routes(&state))
        .merge(tasks::routes(&state))
        .merge(assistant::routes(&state))
        .merge(client_app::routes(&state))
        .merge(client_app_auth::routes(&state))
        .merge(auth::api::routes(&state))
        .merge(help::routes(&state));
    http::with_error_handling(router)
        .layer(TraceLayer::new_for_http().on_response(DefaultOnResponse::new().level(Level::INFO)))
}
