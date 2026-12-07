// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `ClientNotes`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait ClientNotesApi: Send + Sync + 'static {
    fn add(&self, call: &mut Call, ctx: EmployeeCtx, body: AddClientNoteRequest) -> impl Future<Output = Result<ClientNotesListResponse, AppError>> + Send;
    fn delete(&self, call: &mut Call, ctx: EmployeeCtx, body: DeleteClientNoteRequest) -> impl Future<Output = Result<ClientNotesListResponse, AppError>> + Send;
    fn edit(&self, call: &mut Call, ctx: EmployeeCtx, body: EditClientNoteRequest) -> impl Future<Output = Result<ClientNotesListResponse, AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, client_id: ClientId) -> impl Future<Output = Result<ClientNotesListResponse, AppError>> + Send;
}

/// Маршруты [`ClientNotesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn client_notes_routes<S: ClientNotesApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/clients/notes/add",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.add(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/notes/delete",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.delete(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/notes/edit",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.edit(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/notes/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: ClientNotesListQuery = support::query(&call)?;
                    let result = api.list(&mut call, ctx, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct ClientNotesListQuery {
    #[serde(rename = "clientId")]
    client_id: ClientId,
}
