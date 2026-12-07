// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `CustomFields`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::CustomFieldDefinition;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait CustomFieldsApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, entity_type: String) -> impl Future<Output = Result<Vec<CustomFieldDefinition>, AppError>> + Send;
    fn save(&self, call: &mut Call, ctx: EmployeeCtx, body: SaveCustomFieldsRequest) -> impl Future<Output = Result<Vec<CustomFieldDefinition>, AppError>> + Send;
}

/// Маршруты [`CustomFieldsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn custom_fields_routes<S: CustomFieldsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/custom-fields/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: CustomFieldsListQuery = support::query(&call)?;
                    let result = api.list(&mut call, ctx, query.entity_type).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/custom-fields/save",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.save(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct CustomFieldsListQuery {
    #[serde(rename = "entityType")]
    entity_type: String,
}
