// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Memberships`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait MembershipsApi: Send + Sync + 'static {
    fn close(&self, call: &mut Call, ctx: EmployeeCtx, body: CloseMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn extend(&self, call: &mut Call, ctx: EmployeeCtx, body: ExtendMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn freeze(&self, call: &mut Call, ctx: EmployeeCtx, body: FreezeMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn history(&self, call: &mut Call, ctx: EmployeeCtx, body: MembershipHistoryRequest) -> impl Future<Output = Result<MembershipHistoryResponse, AppError>> + Send;
    fn issue(&self, call: &mut Call, ctx: EmployeeCtx, body: IssueMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, body: MembershipListRequest) -> impl Future<Output = Result<MembershipListResponse, AppError>> + Send;
    fn repay_debt(&self, call: &mut Call, ctx: EmployeeCtx, body: RepayDebtRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn revoke(&self, call: &mut Call, ctx: EmployeeCtx, body: RevokeMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn unfreeze(&self, call: &mut Call, ctx: EmployeeCtx, body: UnfreezeMembershipRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn unpaid_sessions(&self, call: &mut Call, ctx: EmployeeCtx, body: UnpaidSessionsRequest) -> impl Future<Output = Result<UnpaidSessionsResponse, AppError>> + Send;
}

/// Маршруты [`MembershipsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn memberships_routes<S: MembershipsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/memberships/close",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.close(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/extend",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.extend(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/freeze",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.freeze(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/history",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.history(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/memberships/issue",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.issue(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/list",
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
            "/api/memberships/repay-debt",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.repay_debt(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/revoke",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.revoke(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/unfreeze",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.unfreeze(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/memberships/unpaid-sessions",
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
