// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Groups`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::GroupId;
use athletica_core::time::LocalDate;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait GroupsApi: Send + Sync + 'static {
    fn create(&self, call: &mut Call, ctx: EmployeeCtx, body: GroupCreateRequest) -> impl Future<Output = Result<GroupDetailResponse, AppError>> + Send;
    fn detail(&self, call: &mut Call, ctx: EmployeeCtx, id: GroupId) -> impl Future<Output = Result<GroupDetailResponse, AppError>> + Send;
    fn edit(&self, call: &mut Call, ctx: EmployeeCtx, body: EditGroupRequest) -> impl Future<Output = Result<GroupDetailResponse, AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, body: GroupListRequest) -> impl Future<Output = Result<GroupListResponse, AppError>> + Send;
    fn list_for_select(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<Vec<GroupSelectItem>, AppError>> + Send;
    fn roster(&self, call: &mut Call, ctx: EmployeeCtx, group_id: GroupId) -> impl Future<Output = Result<GroupRosterResponse, AppError>> + Send;
    fn sessions(&self, call: &mut Call, ctx: EmployeeCtx, group_id: GroupId, from: LocalDate, to: LocalDate) -> impl Future<Output = Result<GroupSessionsResponse, AppError>> + Send;
    fn set_disciplines(&self, call: &mut Call, ctx: EmployeeCtx, body: SetGroupDisciplinesRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn set_employees(&self, call: &mut Call, ctx: EmployeeCtx, body: SetGroupEmployeesRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn set_schedule(&self, call: &mut Call, ctx: EmployeeCtx, body: SetGroupScheduleRequest) -> impl Future<Output = Result<GroupDetailResponse, AppError>> + Send;
}

/// Маршруты [`GroupsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn groups_routes<S: GroupsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/groups/create",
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
            "/api/groups/detail",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: GroupsDetailQuery = support::query(&call)?;
                    let result = api.detail(&mut call, ctx, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/groups/edit",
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
            "/api/groups/list",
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
            "/api/groups/list-for-select",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.list_for_select(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/groups/roster",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: GroupsRosterQuery = support::query(&call)?;
                    let result = api.roster(&mut call, ctx, query.group_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/groups/sessions",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: GroupsSessionsQuery = support::query(&call)?;
                    let result = api.sessions(&mut call, ctx, query.group_id, query.from, query.to).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/groups/set-disciplines",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.set_disciplines(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/groups/set-employees",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.set_employees(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/groups/set-schedule",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.set_schedule(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct GroupsDetailQuery {
    id: GroupId,
}

#[derive(serde::Deserialize)]
struct GroupsRosterQuery {
    #[serde(rename = "groupId")]
    group_id: GroupId,
}

#[derive(serde::Deserialize)]
struct GroupsSessionsQuery {
    #[serde(rename = "groupId")]
    group_id: GroupId,
    from: LocalDate,
    to: LocalDate,
}
