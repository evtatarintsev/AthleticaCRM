// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `BusinessProcesses`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::BusinessProcessId;
use athletica_core::ids::BusinessProcessRunId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait BusinessProcessesApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, page: i32, page_size: i32) -> impl Future<Output = Result<BusinessProcessListResponse, AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: BusinessProcessId) -> impl Future<Output = Result<BusinessProcessDetailResponse, AppError>> + Send;
    fn editor_capabilities(&self, call: &mut Call, ctx: EmployeeCtx, event_type: Option<BusinessProcessEventType>) -> impl Future<Output = Result<BusinessProcessEditorCapabilitiesResponse, AppError>> + Send;
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessCreateRequest) -> impl Future<Output = Result<BusinessProcessDraft, AppError>> + Send;
    fn save_draft(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessSaveDraftRequest) -> impl Future<Output = Result<BusinessProcessDraft, AppError>> + Send;
    fn publish(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessPublishRequest) -> impl Future<Output = Result<BusinessProcessPublishResponse, AppError>> + Send;
    fn disable(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessDisableRequest) -> impl Future<Output = Result<BusinessProcessDisableResponse, AppError>> + Send;
    fn catalog(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<BusinessProcessCatalogResponse, AppError>> + Send;
    fn install_template(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessInstallTemplateRequest) -> impl Future<Output = Result<BusinessProcessDraft, AppError>> + Send;
    fn validate(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessValidateRequest) -> impl Future<Output = Result<BusinessProcessValidationResponse, AppError>> + Send;
    fn preview(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessPreviewRequest) -> impl Future<Output = Result<BusinessProcessPreviewResponse, AppError>> + Send;
    fn runs_list(&self, call: &mut Call, ctx: EmployeeCtx, process_id: Option<BusinessProcessId>, page: i32, page_size: i32) -> impl Future<Output = Result<BusinessProcessRunListResponse, AppError>> + Send;
    fn runs_detail(&self, call: &mut Call, ctx: EmployeeCtx, id: BusinessProcessRunId) -> impl Future<Output = Result<BusinessProcessRunDetailResponse, AppError>> + Send;
    fn runs_retry(&self, call: &mut Call, ctx: EmployeeCtx, body: BusinessProcessRetryRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`BusinessProcessesApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn business_processes_routes<S: BusinessProcessesApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/business-processes/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: BusinessProcessesListQuery = support::query(&call)?;
                    let result = api.list(&mut call, ctx, query.page.unwrap_or(0), query.page_size.unwrap_or(50)).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: BusinessProcessesDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/editor-capabilities",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: BusinessProcessesEditorCapabilitiesQuery = support::query(&call)?;
                    let result = api.editor_capabilities(&mut call, ctx, query.event_type).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/create",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.create(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/save-draft",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.save_draft(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/publish",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.publish(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/disable",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.disable(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/catalog",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.catalog(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/install-template",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.install_template(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/validate",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.validate(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/preview",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.preview(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/runs/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: BusinessProcessesRunsListQuery = support::query(&call)?;
                    let result = api.runs_list(&mut call, ctx, query.process_id, query.page.unwrap_or(0), query.page_size.unwrap_or(50)).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/runs/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: BusinessProcessesRunsDetailQuery = support::query(&call)?;
                    let result = api.runs_detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/business-processes/runs/retry",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.runs_retry(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct BusinessProcessesListQuery {
    #[serde(default)]
    page: Option<i32>,
    #[serde(rename = "pageSize", default)]
    page_size: Option<i32>,
}

#[derive(serde::Deserialize)]
struct BusinessProcessesDetailQuery {
    id: BusinessProcessId,
}

#[derive(serde::Deserialize)]
struct BusinessProcessesEditorCapabilitiesQuery {
    #[serde(rename = "eventType", default)]
    event_type: Option<BusinessProcessEventType>,
}

#[derive(serde::Deserialize)]
struct BusinessProcessesRunsListQuery {
    #[serde(rename = "processId", default)]
    process_id: Option<BusinessProcessId>,
    #[serde(default)]
    page: Option<i32>,
    #[serde(rename = "pageSize", default)]
    page_size: Option<i32>,
}

#[derive(serde::Deserialize)]
struct BusinessProcessesRunsDetailQuery {
    id: BusinessProcessRunId,
}
