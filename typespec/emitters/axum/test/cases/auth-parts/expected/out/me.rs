// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Me`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get};
use crate::support::{self, Call};
use example::auth::ClientContext;
use example::auth::Resolver;
use std::sync::Arc;
use super::models::*;

pub trait MeApi: Send + Sync + 'static {
    fn profile(&self, call: &mut Call, ctx: ClientContext) -> impl Future<Output = Result<Profile, AppError>> + Send;
    fn terms(&self, call: &mut Call) -> impl Future<Output = Result<String, AppError>> + Send;
}

/// Маршруты [`MeApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn me_routes<S: MeApi, R: Resolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/me",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.client(&call.request).await?;
                    let result = api.profile(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/terms",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let result = api.terms(&mut call).await?;
                    Ok::<Response, AppError>(support::text_response(call, StatusCode::OK, result))
                }
            }),
        )
}
