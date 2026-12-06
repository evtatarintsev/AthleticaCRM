// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Home`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait HomeApi: Send + Sync + 'static {
    fn today_sessions(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<TodaySessionsResponse, AppError>> + Send;
    fn unclosed_sessions(&self, call: &mut Call, ctx: EmployeeCtx, limit: i32) -> impl Future<Output = Result<UnclosedSessionsResponse, AppError>> + Send;
}

/// Маршруты [`HomeApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn home_routes<S: HomeApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/home/today-sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.today_sessions(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/home/unclosed-sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: HomeUnclosedSessionsQuery = support::query(&call)?;
                    let result = api.unclosed_sessions(&mut call, ctx, query.limit.unwrap_or(10)).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct HomeUnclosedSessionsQuery {
    #[serde(default)]
    limit: Option<i32>,
}
