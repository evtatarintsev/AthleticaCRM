// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `PublicSchedule`.

use athletica_core::errors::AppError;
use athletica_core::time::LocalDate;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait PublicScheduleApi: Send + Sync + 'static {
    fn schedule_widget(&self, call: &mut Call, key: String, from: Option<LocalDate>, to: Option<LocalDate>) -> impl Future<Output = Result<PublicScheduleResponse, AppError>> + Send;
}

/// Маршруты [`PublicScheduleApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn public_schedule_routes<S: PublicScheduleApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/api/public/schedule-widget",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: PublicScheduleScheduleWidgetQuery = support::query(&call)?;
                    let result = api.schedule_widget(&mut call, query.key, query.from, query.to).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct PublicScheduleScheduleWidgetQuery {
    key: String,
    #[serde(default)]
    from: Option<LocalDate>,
    #[serde(default)]
    to: Option<LocalDate>,
}
