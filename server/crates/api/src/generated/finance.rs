// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Finance`.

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

pub trait FinanceApi: Send + Sync + 'static {
    fn advance_adjust(&self, call: &mut Call, ctx: EmployeeCtx, body: AdjustAdvanceRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn advance_payout(&self, call: &mut Call, ctx: EmployeeCtx, body: PayoutAdvanceRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn advance_top_up(&self, call: &mut Call, ctx: EmployeeCtx, body: TopUpAdvanceRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn cash_flow(&self, call: &mut Call, ctx: EmployeeCtx, body: CashFlowReportRequest) -> impl Future<Output = Result<CashFlowReportResponse, AppError>> + Send;
    fn cash_flow_export(&self, call: &mut Call, ctx: EmployeeCtx, body: CashFlowReportRequest) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
    fn client_ledger(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientLedgerRequest) -> impl Future<Output = Result<ClientLedgerResponse, AppError>> + Send;
    fn client_payment_options(&self, call: &mut Call, ctx: EmployeeCtx, body: ClientLedgerRequest) -> impl Future<Output = Result<ClientLedgerResponse, AppError>> + Send;
    fn expense(&self, call: &mut Call, ctx: EmployeeCtx, body: CashOperationRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn income(&self, call: &mut Call, ctx: EmployeeCtx, body: CashOperationRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn journal(&self, call: &mut Call, ctx: EmployeeCtx, body: CashJournalRequest) -> impl Future<Output = Result<CashJournalResponse, AppError>> + Send;
    fn journal_export(&self, call: &mut Call, ctx: EmployeeCtx, body: CashJournalRequest) -> impl Future<Output = Result<Vec<u8>, AppError>> + Send;
    fn operations_reverse(&self, call: &mut Call, ctx: EmployeeCtx, body: ReverseTransactionRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn payments_reverse(&self, call: &mut Call, ctx: EmployeeCtx, body: ReverseTransactionRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn transfer(&self, call: &mut Call, ctx: EmployeeCtx, body: TransferCashRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`FinanceApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn finance_routes<S: FinanceApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/finance/advance/adjust",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.advance_adjust(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/advance/payout",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.advance_payout(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/advance/top-up",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.advance_top_up(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/cash-flow",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.cash_flow(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/finance/cash-flow/export",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.cash_flow_export(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, None, result))
                }
            }),
        )
        .route(
            "/api/finance/client-ledger",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.client_ledger(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/finance/client-payment-options",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.client_payment_options(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/finance/expense",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.expense(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/income",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.income(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/journal",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/finance/journal/export",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal_export(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::bytes_response(call, StatusCode::OK, None, result))
                }
            }),
        )
        .route(
            "/api/finance/operations/reverse",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.operations_reverse(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/payments/reverse",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.payments_reverse(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/finance/transfer",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.transfer(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}
