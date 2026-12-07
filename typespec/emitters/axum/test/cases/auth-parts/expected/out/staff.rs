// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Staff`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use example::auth::Resolver;
use example::auth::StaffContext;
use std::sync::Arc;
use super::models::*;

pub trait StaffApi: Send + Sync + 'static {
    fn ping(&self, call: &mut Call, ctx: StaffContext, limit: i32) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`StaffApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn staff_routes<S: StaffApi, R: Resolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/ping",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.staff(&call.request).await?;
                    let query: StaffPingQuery = support::query(&call)?;
                    api.ping(&mut call, ctx, query.limit.unwrap_or(50)).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct StaffPingQuery {
    #[serde(default)]
    limit: Option<i32>,
}
