// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Demo`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use example::Level;
use example::ids::ClientId;
use std::sync::Arc;
use super::models::*;

pub trait DemoApi: Send + Sync + 'static {
    fn draw(&self, call: &mut Call, drawing: Drawing) -> impl Future<Output = Result<(), AppError>> + Send;
    fn get_client(&self, call: &mut Call, id: ClientId, level: Option<Level>, manager: Option<ClientId>) -> impl Future<Output = Result<Client, AppError>> + Send;
    fn set_channel(&self, call: &mut Call, channel: Channel) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`DemoApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn demo_routes<S: DemoApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/drawings",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let drawing = support::json(&call, body).await?;
                    api.draw(&mut call, drawing).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
        .route(
            "/clients/{id}",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let path: DemoGetClientPath = support::path(&mut call).await?;
                    let query: DemoGetClientQuery = support::query(&call)?;
                    let header: DemoGetClientHeader = support::header(&call)?;
                    let result = api.get_client(&mut call, path.id, query.level, header.manager).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/channels",
            post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let channel = support::json(&call, body).await?;
                    api.set_channel(&mut call, channel).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct DemoGetClientPath {
    id: ClientId,
}

#[derive(serde::Deserialize)]
struct DemoGetClientQuery {
    #[serde(default)]
    level: Option<Level>,
}

#[derive(serde::Deserialize)]
struct DemoGetClientHeader {
    #[serde(rename = "x-manager", default)]
    manager: Option<ClientId>,
}
