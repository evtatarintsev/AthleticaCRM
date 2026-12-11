// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Операции `Notifications`.

use athletica_core::auth::AuthResolver;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::NotificationId;
use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use crate::support::{self, Call};
use std::sync::Arc;
use super::models::*;

pub trait NotificationsApi: Send + Sync + 'static {
    /// Возвращает уведомления получателя. Фильтр id ограничивает список, unreadCount остаётся общим.
    fn list(&self, call: &mut Call, ctx: EmployeeCtx, is_read: Option<bool>, id: Option<NotificationId>) -> impl Future<Output = Result<NotificationsResponse, AppError>> + Send;
    fn mark_all_read(&self, call: &mut Call, ctx: EmployeeCtx) -> impl Future<Output = Result<(), AppError>> + Send;
    fn mark_as_read(&self, call: &mut Call, ctx: EmployeeCtx, body: MarkNotificationsReadRequest) -> impl Future<Output = Result<(), AppError>> + Send;
}

/// Маршруты [`NotificationsApi`]: контекст по схеме аутентификации — до разбора запроса, ошибки — ответы [`AppError`].
pub fn notifications_routes<S: NotificationsApi, R: AuthResolver>(api: Arc<S>, auth: Arc<R>) -> Router {
    Router::new()
        .route(
            "/api/notifications",
            get({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let query: NotificationsListQuery = support::query(&call)?;
                    let result = api.list(&mut call, ctx, query.is_read, query.id).await?;
                    Ok::<Response, AppError>(support::json_response(call, StatusCode::OK, &result))
                }
            }),
        )
        .route(
            "/api/notifications/mark-all-read",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, _) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    api.mark_all_read(&mut call, ctx).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
        .route(
            "/api/notifications/mark-as-read",
            post({
                let (api, auth) = (Arc::clone(&api), Arc::clone(&auth));
                move |request: Request| async move {
                    let (mut call, body) = Call::new(request);
                    let ctx = auth.employee(&call.request).await?;
                    let body = support::json(&call, body).await?;
                    api.mark_as_read(&mut call, ctx, body).await?;
                    Ok::<Response, AppError>(support::unit_response(call, StatusCode::OK))
                }
            }),
        )
}

#[derive(serde::Deserialize)]
struct NotificationsListQuery {
    #[serde(rename = "isRead", default)]
    is_read: Option<bool>,
    #[serde(default)]
    id: Option<NotificationId>,
}
