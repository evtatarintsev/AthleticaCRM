// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Clients`.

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

pub trait ClientsApi: Send + Sync + 'static {
    fn add_to_group(&self, call: &mut Call, ctx: EmployeeCtx, body: AddClientsToGroupRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn add_to_groups(&self, call: &mut Call, ctx: EmployeeCtx, body: AddClientToGroupsRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn archive(&self, call: &mut Call, ctx: EmployeeCtx, body: ArchiveClientRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: CreateClientRequest) -> impl Future<Output = Result<ClientDetailResponse, AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: ClientId) -> impl Future<Output = Result<ClientDetailResponse, AppError>> + Send;
    fn docs_attach(&self, call: &mut Call, ctx: EmployeeCtx, body: AttachClientDocRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn docs_delete(&self, call: &mut Call, ctx: EmployeeCtx, body: DeleteClientDocRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn docs_rename(&self, call: &mut Call, ctx: EmployeeCtx, body: RenameClientDocRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn edit(&self, call: &mut Call, ctx: EmployeeCtx, body: EditClientRequest) -> impl Future<Output = Result<ClientDetailResponse, AppError>> + Send;
    fn export(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientExportRequest) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientListRequest) -> impl Future<Output = Result<ClientListResponse, AppError>> + Send;
    fn medical_certificate_clear(&self, call: &mut Call, ctx: EmployeeCtx, body: MedicalCertificateClientRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn medical_certificate_confirm(&self, call: &mut Call, ctx: EmployeeCtx, body: ConfirmMedicalCertificateRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn medical_certificate_reject(&self, call: &mut Call, ctx: EmployeeCtx, body: MedicalCertificateClientRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn medical_certificate_set(&self, call: &mut Call, ctx: EmployeeCtx, body: SetMedicalCertificateRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn remove_from_group(&self, call: &mut Call, ctx: EmployeeCtx, body: RemoveClientFromGroupRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn restore(&self, call: &mut Call, ctx: EmployeeCtx, body: RestoreClientRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn unpaid_sessions(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientUnpaidSessionsRequest) -> impl Future<Output = Result<UnpaidSessionsResponse, AppError>> + Send;
}

/// Маршруты [`ClientsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn clients_routes<S: ClientsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/clients/add-to-group",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.add_to_group(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/add-to-groups",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.add_to_groups(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/archive",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.archive(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/create",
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
            "/api/clients/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: ClientsDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/docs/attach",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.docs_attach(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/docs/delete",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.docs_delete(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/docs/rename",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.docs_rename(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/edit",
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
            "/api/clients/export",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.export(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, None, result))
                }
            }),
        )
        .route(
            "/api/clients/list",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.list(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/clients/medical-certificate/clear",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.medical_certificate_clear(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/medical-certificate/confirm",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.medical_certificate_confirm(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/medical-certificate/reject",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.medical_certificate_reject(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/medical-certificate/set",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.medical_certificate_set(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/remove-from-group",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.remove_from_group(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/restore",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.restore(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/clients/unpaid-sessions",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.unpaid_sessions(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct ClientsDetailQuery {
    id: ClientId,
}
