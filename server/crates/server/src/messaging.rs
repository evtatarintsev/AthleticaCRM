//! Раздел 6, переписка с клиентами — реализация `MessagingApi` (аналог `routes/MessagingRoutes.kt`): диалоги,
//! отправка сообщений, «Входящие» и разбор неразобранных чатов.
//!
//! Отправка только ставит сообщение в outbox (`messages` + `message_deliveries` в состоянии `PENDING`): провайдеру
//! его отправляет воркер доставки `workers::messages` (до задачи 14.4 — Kotlin `MessageDispatcher`).

use std::sync::Arc;

use api::generated::messaging::{MessagingApi, messaging_routes};
use api::generated::models::{
    AssignChatRequest, ClientChannelsResponse, ConversationResponse, InboxCounterResponse,
    InboxFilterSchema, InboxListResponse, MarkConversationReadRequest, SendMessageRequest,
    TriageChatMessagesResponse,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, ClientId};
use athletica_core::time::Instant;
use axum::Router;
use i18n::messaging::INVALID_TIMESTAMP;

use crate::state::AppState;

/// Максимальный размер страницы «Входящих».
const MAX_INBOX_PAGE_SIZE: i32 = 100;

/// Маршруты переписки над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    messaging_routes(state.clone(), state.clone())
}

impl MessagingApi for AppState {
    async fn channels(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        client_id: ClientId,
    ) -> Result<ClientChannelsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::messaging::client_channels(&ctx, &mut conn, client_id).await
    }

    async fn conversation(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        client_id: ClientId,
    ) -> Result<ConversationResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::messaging::conversation(&ctx, &mut conn, client_id).await
    }

    /// Ставит сообщение в outbox и в той же транзакции возвращает обновлённый диалог.
    async fn send(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SendMessageRequest,
    ) -> Result<ConversationResponse, AppError> {
        let mut tx = self.db.begin().await?;
        domain::messaging::send_message(
            &ctx,
            &mut tx,
            body.client_id,
            body.channel_integration_id,
            &body.body,
            body.contact_id,
            self.clock.now(),
        )
        .await?;
        let conversation = read::messaging::conversation(&ctx, &mut tx, body.client_id).await?;
        tx.commit().await?;
        Ok(conversation)
    }

    /// Момент `upTo` — ISO-8601 со смещением; негодный — `INVALID_TIMESTAMP` до открытия транзакции.
    async fn conversation_read(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MarkConversationReadRequest,
    ) -> Result<(), AppError> {
        let up_to: Instant = body
            .up_to
            .parse()
            .map_err(|_| AppError::domain("INVALID_TIMESTAMP", INVALID_TIMESTAMP.get(ctx.lang)))?;
        let mut tx = self.db.begin().await?;
        domain::messaging::mark_conversation_read(&ctx, &mut tx, body.client_id, up_to.0).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn inbox_list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        filter: InboxFilterSchema,
        limit: i32,
        offset: i32,
    ) -> Result<InboxListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::messaging::inbox_list(
            &ctx,
            &mut conn,
            filter,
            limit.clamp(1, MAX_INBOX_PAGE_SIZE),
            offset.max(0),
        )
        .await
    }

    async fn inbox_counter(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<InboxCounterResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::messaging::inbox_counter(&ctx, &mut conn).await
    }

    async fn triage_chat(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        integration_id: ChannelIntegrationId,
        address: String,
    ) -> Result<TriageChatMessagesResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::messaging::triage_chat(&ctx, &mut conn, integration_id, &address).await
    }

    async fn triage_assign(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssignChatRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        domain::inbound::assign_chat(
            &ctx,
            &mut tx,
            body.integration_id,
            &body.address,
            body.client_id,
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use api::generated::models::{InboxItemSchema, MessageSchema};
    use athletica_core::clock::TestClock;
    use athletica_core::enums::ContactType;
    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use domain::testing::MessagingFixture;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `MessagingApi` и `ChannelsApi` по спеке с методом.
    const OPERATIONS: [(&str, &str); 13] = [
        ("GET", "/api/messaging/channels"),
        ("GET", "/api/messaging/conversation"),
        ("POST", "/api/messaging/conversation/read"),
        ("GET", "/api/messaging/inbox/counter"),
        ("GET", "/api/messaging/inbox/list"),
        ("POST", "/api/messaging/send"),
        ("POST", "/api/messaging/triage/assign"),
        ("GET", "/api/messaging/triage/chat"),
        ("POST", "/api/channels/create"),
        ("POST", "/api/channels/delete"),
        ("GET", "/api/channels/list"),
        ("POST", "/api/channels/set-enabled"),
        ("POST", "/api/channels/update"),
    ];

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let state = Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), pool).unwrap());
        for (method, path) in OPERATIONS {
            let request = Request::builder()
                .method(Method::from_bytes(method.as_bytes()).unwrap())
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let response = crate::app(state.clone()).oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    /// Отправка ставит сообщение в outbox с моментом бизнес-часов и отдаёт диалог; прочтение принимает только
    /// момент со смещением и обнуляет непрочитанное.
    #[tokio::test]
    async fn send_returns_conversation_and_read_parses_timestamp() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let sms = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Иванов").await;
        fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79990001122")
            .await;
        let clock = Arc::new(TestClock::new());
        clock.set("2036-12-07T10:00:00Z".parse().unwrap()).unwrap();
        let state = AppState {
            clock: clock.clone(),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), db.pool.clone()).unwrap()
        };

        let conversation = state
            .send(
                &mut call(),
                ctx.clone(),
                SendMessageRequest {
                    client_id: client,
                    channel_integration_id: sms,
                    body: "Ждём вас".into(),
                    contact_id: None,
                },
            )
            .await
            .unwrap();
        let [MessageSchema::Outbound(message)] = &conversation.messages[..] else {
            panic!("ожидалось одно исходящее: {conversation:?}");
        };
        assert!(
            message.created_at.starts_with("2036-12-07T10:00:00"),
            "момент — из бизнес-часов"
        );
        assert_eq!(message.deliveries[0].channel_integration_id, sms);

        let mut tx = db.pool.begin().await.unwrap();
        domain::inbound::receive_inbound(
            (&ctx).into(),
            &mut tx,
            bot,
            "chat-1",
            "Ответ",
            "2036-12-07T10:05:00Z".parse().unwrap(),
        )
        .await
        .unwrap();
        domain::channels::link((&ctx).into(), &mut tx, bot, client, "chat-1")
            .await
            .unwrap();
        domain::inbound::receive_inbound(
            (&ctx).into(),
            &mut tx,
            bot,
            "chat-1",
            "Ещё",
            "2036-12-07T10:06:00Z".parse().unwrap(),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let unread = |items: Vec<InboxItemSchema>| match &items[..] {
            [InboxItemSchema::Client(it), ..] => it.unread_count,
            other => panic!("ожидалась беседа: {other:?}"),
        };
        let page = state
            .inbox_list(&mut call(), ctx.clone(), InboxFilterSchema::All, 0, -5)
            .await
            .unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.total, 2);
        assert_eq!(unread(page.items), 1);

        for bad in ["2036-12-07T10:06:00", "вчера"] {
            let error = state
                .conversation_read(
                    &mut call(),
                    ctx.clone(),
                    MarkConversationReadRequest {
                        client_id: client,
                        up_to: bad.into(),
                    },
                )
                .await
                .unwrap_err();
            assert_eq!(error.code(), "INVALID_TIMESTAMP");
        }
        state
            .conversation_read(
                &mut call(),
                ctx.clone(),
                MarkConversationReadRequest {
                    client_id: client,
                    up_to: "2036-12-07T13:06:00+03:00".into(),
                },
            )
            .await
            .unwrap();
        let counter = state.inbox_counter(&mut call(), ctx.clone()).await.unwrap();
        assert_eq!(counter.count, 1, "остался неразобранный чат");
    }

    /// Разбор чата: сообщения чата видны только своей организации, привязка к чужому клиенту или чужого чата —
    /// `NOT_FOUND`, как в Kotlin.
    #[tokio::test]
    async fn triage_is_scoped_to_organization() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let bot = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        fixture.receipt(ctx.org_id, bot, "chat-1", "Кто это?").await;
        let state =
            AppState::new(&Config::from_lookup(|_| None).unwrap(), db.pool.clone()).unwrap();

        for (viewer, expected) in [(&ctx, 1), (&other, 0)] {
            let chat = state
                .triage_chat(&mut call(), viewer.clone(), bot, "chat-1".into())
                .await
                .unwrap();
            assert_eq!(chat.messages.len(), expected);
        }

        let foreign_client = fixture.client(other.org_id, "Чужой").await;
        let error = state
            .triage_assign(
                &mut call(),
                ctx.clone(),
                AssignChatRequest {
                    integration_id: bot,
                    address: "chat-1".into(),
                    client_id: foreign_client,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "NOT_FOUND");
        let own = fixture.client(ctx.org_id, "Свой").await;
        let error = state
            .triage_assign(
                &mut call(),
                other.clone(),
                AssignChatRequest {
                    integration_id: bot,
                    address: "chat-1".into(),
                    client_id: own,
                },
            )
            .await
            .unwrap_err();
        assert_eq!(error.code(), "NOT_FOUND");
        state
            .triage_assign(
                &mut call(),
                ctx.clone(),
                AssignChatRequest {
                    integration_id: bot,
                    address: "chat-1".into(),
                    client_id: own,
                },
            )
            .await
            .unwrap();
        let conversation = state
            .conversation(&mut call(), ctx.clone(), own)
            .await
            .unwrap();
        assert_eq!(conversation.messages.len(), 1);
        let foreign = state
            .conversation(&mut call(), other.clone(), own)
            .await
            .unwrap();
        assert!(foreign.messages.is_empty());
        let channels = state
            .channels(&mut call(), other.clone(), own)
            .await
            .unwrap();
        assert!(channels.channels.is_empty());
    }
}
