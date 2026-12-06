// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Pets`.

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{delete, get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait PetsApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, limit: Option<i32>) -> impl Future<Output = Result<Vec<Pet>, AppError>> + Send;
    fn read(&self, call: &mut Call, id: i64, trace_id: String) -> impl Future<Output = Result<Pet, AppError>> + Send;
    fn create(&self, call: &mut Call, pet: Pet) -> impl Future<Output = Result<Pet, AppError>> + Send;
    fn delete(&self, call: &mut Call, id: i64) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`PetsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn pets_routes<S: PetsApi>(api: Arc<S>) -> Router {
    Router::new()
        .route(
            "/pets",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let query: PetsListQuery = support::query(&call)?;
                    let result = api.list(&mut call, query.limit).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            })
            .post({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let pet = support::json(&call, body).await?;
                    let result = api.create(&mut call, pet).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/pets/{id}",
            get({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let path: PetsReadPath = support::path(&mut call).await?;
                    let header: PetsReadHeader = support::header(&call)?;
                    let result = api.read(&mut call, path.id, header.trace_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            })
            .delete({
                let api = Arc::clone(&api);
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let path: PetsDeletePath = support::path(&mut call).await?;
                    api.delete(&mut call, path.id).await?;
                    Ok::<Response, AppError>(support::empty_response(call, StatusCode::NO_CONTENT))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct PetsListQuery {
    #[serde(default)]
    limit: Option<i32>,
}

#[derive(serde::Deserialize)]
struct PetsReadPath {
    id: i64,
}

#[derive(serde::Deserialize)]
struct PetsReadHeader {
    #[serde(rename = "x-trace-id")]
    trace_id: String,
}

#[derive(serde::Deserialize)]
struct PetsDeletePath {
    id: i64,
}
