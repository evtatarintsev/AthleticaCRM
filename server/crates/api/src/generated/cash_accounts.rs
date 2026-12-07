// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `CashAccounts`.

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

pub trait CashAccountsApi: Send + Sync + 'static {
    fn list(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<CashAccountBalancesResponse, AppError>> + Send;
    fn archive(&self, call: &mut Call, ctx: EmployeeCtx, body: ArchiveCashAccountRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn save(&self, call: &mut Call, ctx: EmployeeCtx, body: SaveCashAccountRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`CashAccountsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn cash_accounts_routes<S: CashAccountsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/finance/cash-accounts",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.list(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/finance/cash-accounts/archive",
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
            "/api/finance/cash-accounts/save",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.save(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}
