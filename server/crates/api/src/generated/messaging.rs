// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Messaging`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::ChannelIntegrationId;
use athletica_core::ids::ClientId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait MessagingApi: Send + Sync + 'static {
    fn channels(&self, call: &mut Call, ctx: EmployeeCtx, client_id: ClientId) -> impl Future<Output = Result<ClientChannelsResponse, AppError>> + Send;
    fn conversation(&self, call: &mut Call, ctx: EmployeeCtx, client_id: ClientId) -> impl Future<Output = Result<ConversationResponse, AppError>> + Send;
    fn conversation_read(&self, call: &mut Call, ctx: EmployeeCtx, body: MarkConversationReadRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn inbox_counter(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<InboxCounterResponse, AppError>> + Send;
    fn inbox_list(&self, call: &mut Call, ctx: EmployeeCtx, filter: InboxFilterSchema, limit: i32, offset: i32) -> impl Future<Output = Result<InboxListResponse, AppError>> + Send;
    fn send(&self, call: &mut Call, ctx: EmployeeCtx, body: SendMessageRequest) -> impl Future<Output = Result<ConversationResponse, AppError>> + Send;
    fn triage_assign(&self, call: &mut Call, ctx: EmployeeCtx, body: AssignChatRequest) -> impl Future<Output = Result<(), AppError>> + Send;
    fn triage_chat(&self, call: &mut Call, ctx: EmployeeCtx, integration_id: ChannelIntegrationId, address: String) -> impl Future<Output = Result<TriageChatMessagesResponse, AppError>> + Send;
}

/// Маршруты [`MessagingApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn messaging_routes<S: MessagingApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/messaging/channels",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: MessagingChannelsQuery = support::query(&call)?;
                    let result = api.channels(&mut call, ctx, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/messaging/conversation",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: MessagingConversationQuery = support::query(&call)?;
                    let result = api.conversation(&mut call, ctx, query.client_id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/messaging/conversation/read",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.conversation_read(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/messaging/inbox/counter",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let result = api.inbox_counter(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/messaging/inbox/list",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: MessagingInboxListQuery = support::query(&call)?;
                    let result = api.inbox_list(&mut call, ctx, query.filter.unwrap_or(InboxFilterSchema::All), query.limit.unwrap_or(50), query.offset.unwrap_or(0)).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/messaging/send",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    let result = api.send(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/messaging/triage/assign",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.triage_assign(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/messaging/triage/chat",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: MessagingTriageChatQuery = support::query(&call)?;
                    let result = api.triage_chat(&mut call, ctx, query.integration_id, query.address).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct MessagingChannelsQuery {
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct MessagingConversationQuery {
    #[serde(rename = "clientId")]
    client_id: ClientId,
}

#[derive(serde::Deserialize)]
struct MessagingInboxListQuery {
    #[serde(default)]
    filter: Option<InboxFilterSchema>,
    #[serde(default)]
    limit: Option<i32>,
    #[serde(default)]
    offset: Option<i32>,
}

#[derive(serde::Deserialize)]
struct MessagingTriageChatQuery {
    #[serde(rename = "integrationId")]
    integration_id: ChannelIntegrationId,
    address: String,
}
