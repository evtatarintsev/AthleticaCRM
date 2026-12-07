// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Uploads`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::UploadId;
use axum::Router;
use axum::extract::Multipart;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait UploadsApi: Send + Sync + 'static {
    fn upload(&self, call: &mut Call, ctx: EmployeeCtx, body: Multipart) -> impl Future<Output = Result<UploadResponse, AppError>> + Send;
    fn info(&self, call: &mut Call, ctx: EmployeeCtx, id: UploadId) -> impl Future<Output = Result<UploadResponse, AppError>> + Send;
}

/// Маршруты [`UploadsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn uploads_routes<S: UploadsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/upload",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::multipart(&call, body).await?;
                    let result = api.upload(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/upload/info",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: UploadsInfoQuery = support::query(&call)?;
                    let result = api.info(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct UploadsInfoQuery {
    id: UploadId,
}
