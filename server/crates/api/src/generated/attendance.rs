// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Attendance`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use athletica_core::ids::GroupId;
use athletica_core::ids::SessionId;
use athletica_core::time::LocalDate;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait AttendanceApi: Send + Sync + 'static {
    fn client(&self, call: &mut Call, ctx: EmployeeCtx, client_id: ClientId, from: LocalDate, to: LocalDate) -> impl Future<Output = Result<ClientAttendanceResponse, AppError>> + Send;
    fn group(&self, call: &mut Call, ctx: EmployeeCtx, group_id: GroupId, from: LocalDate, to: LocalDate) -> impl Future<Output = Result<GroupAttendanceResponse, AppError>> + Send;
    fn complete(&self, call: &mut Call, ctx: EmployeeCtx, body: CompleteSessionRequest) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
    fn debit_preview(&self, call: &mut Call, ctx: EmployeeCtx, session_id: SessionId) -> impl Future<Output = Result<SessionDebitPreviewResponse, AppError>> + Send;
    fn journal(&self, call: &mut Call, ctx: EmployeeCtx, session_id: SessionId) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
    fn journal_add_participant(&self, call: &mut Call, ctx: EmployeeCtx, body: JournalParticipantRequest) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
    fn journal_mark(&self, call: &mut Call, ctx: EmployeeCtx, body: MarkAttendanceRequest) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
    fn journal_mark_remaining_absent(&self, call: &mut Call, ctx: EmployeeCtx, body: MarkRemainingAbsentRequest) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
    fn journal_remove_participant(&self, call: &mut Call, ctx: EmployeeCtx, body: JournalParticipantRequest) -> impl Future<Output = Result<SessionJournalResponse, AppError>> + Send;
}

/// Маршруты [`AttendanceApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn attendance_routes<S: AttendanceApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/attendance/client",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AttendanceClientQuery = support::query(&call)?;
                    let result = api.client(&mut call, ctx, query.client_id, query.from, query.to).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/attendance/group",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AttendanceGroupQuery = support::query(&call)?;
                    let result = api.group(&mut call, ctx, query.group_id, query.from, query.to).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/complete",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.complete(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/debit-preview",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AttendanceDebitPreviewQuery = support::query(&call)?;
                    let result = api.debit_preview(&mut call, ctx, query.session_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/journal",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: AttendanceJournalQuery = support::query(&call)?;
                    let result = api.journal(&mut call, ctx, query.session_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/journal/add-participant",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal_add_participant(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/journal/mark",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal_mark(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/journal/mark-remaining-absent",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal_mark_remaining_absent(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/sessions/journal/remove-participant",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.journal_remove_participant(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct AttendanceClientQuery {
    #[serde(rename = "clientId")]
    client_id: ClientId,
    from: LocalDate,
    to: LocalDate,
}

#[derive(serde::Deserialize)]
struct AttendanceGroupQuery {
    #[serde(rename = "groupId")]
    group_id: GroupId,
    from: LocalDate,
    to: LocalDate,
}

#[derive(serde::Deserialize)]
struct AttendanceDebitPreviewQuery {
    #[serde(rename = "sessionId")]
    session_id: SessionId,
}

#[derive(serde::Deserialize)]
struct AttendanceJournalQuery {
    #[serde(rename = "sessionId")]
    session_id: SessionId,
}
