//! Переписка сотрудника с клиентом — аналог `usecases/messaging/Messaging.kt` и `ConversationRead.kt`.

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, ClientContactId, ClientId};
use jiff::Timestamp;
use sqlx::PgConnection;

use crate::conversations::{self, Author};
use crate::{channels, clients, deliveries};

/// Отправляет сообщение [body] клиенту [client_id] через интеграцию [integration_id] в момент [now]: сообщение
/// и доставка `PENDING` пишутся в одной транзакции, адрес получателя разрешается после проверки включённости
/// канала (контакт [contact_id] или связка). Отправляет провайдеру воркер доставки.
pub async fn send_message(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    integration_id: ChannelIntegrationId,
    body: &str,
    contact_id: Option<ClientContactId>,
    now: Timestamp,
) -> Result<(), AppError> {
    // TODO: ограничить право отправки отдельным UserPermission (например, CAN_SEND_MESSAGES),
    // когда появится дефолтная роль, которой это право выдаётся.
    let actor: Actor<'_> = ctx.into();
    let integration = channels::by_id(ctx, tx, integration_id).await?;
    let conversation = conversations::for_client(actor, tx, client_id).await?;
    let message = conversation
        .append_outbound(actor, tx, Author::Employee(ctx.employee.id), body, now)
        .await?;
    let channel = deliveries::enabled_channel(ctx, tx, integration.id).await?;
    let address = integration
        .recipient_address(ctx, tx, client_id, contact_id)
        .await?;
    deliveries::create(ctx, tx, message, channel, &address, now).await?;
    conversation.touch(actor, tx).await
}

/// Отмечает беседу с клиентом [client_id] прочитанной до момента [up_to] — последнего показанного сообщения;
/// прочитанность общая для организации, горизонт только растёт. Беседы нет — ничего не делает; клиента нет в
/// организации — `CLIENT_NOT_FOUND`.
pub async fn mark_conversation_read(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    up_to: Timestamp,
) -> Result<(), AppError> {
    clients::by_id(ctx, tx, client_id).await?;
    let Some(conversation) = conversations::by_client(ctx.into(), tx, client_id).await? else {
        return Ok(());
    };
    conversations::mark_read(ctx, tx, conversation.id, up_to).await
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use athletica_core::enums::ContactType;
    use athletica_core::testing::TestDb;
    use serde_json::Value;

    use super::*;
    use crate::testing::MessagingFixture;

    /// Момент отправки в тестах — момент эталона.
    fn sent_at() -> Timestamp {
        "2026-12-07T10:00:00Z".parse().unwrap()
    }

    async fn deliveries(db: &TestDb) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT state, recipient_address FROM message_deliveries ORDER BY created_at, id",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap()
    }

    async fn conversations(db: &TestDb) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM conversations")
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    async fn send(
        db: &TestDb,
        ctx: &EmployeeCtx,
        client: ClientId,
        integration: ChannelIntegrationId,
        contact: Option<ClientContactId>,
    ) -> Result<(), AppError> {
        let mut tx = db.pool.begin().await?;
        send_message(
            ctx,
            &mut tx,
            client,
            integration,
            "Привет",
            contact,
            sent_at(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Строки, которые отправка пишет для воркера доставки Kotlin, совпадают с эталоном
    /// `testdata/messaging/outbound.json` (его же читает Kotlin `RustOutboxRowsTest`): идентификаторы заменены
    /// идентификаторами эталона, моменты — в UTC.
    #[tokio::test]
    async fn send_writes_outbox_rows_like_kotlin() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let integration = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79990001122")
            .await;
        send(&db, &ctx, client, integration, None).await.unwrap();

        let mut conn = db.pool.acquire().await.unwrap();
        sqlx::query("SET TIME ZONE 'UTC'")
            .execute(&mut *conn)
            .await
            .unwrap();
        let (message, delivery): (Value, Value) = sqlx::query_as(
            "SELECT to_jsonb(m), to_jsonb(d) FROM messages m JOIN message_deliveries d ON d.message_id = m.id",
        )
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let golden: Value =
            serde_json::from_str(include_str!("../testdata/messaging/outbound.json")).unwrap();
        let ids: HashMap<String, &str> = [
            (ctx.org_id.to_string(), "org"),
            (
                message["conversation_id"].as_str().unwrap().to_owned(),
                "conversation",
            ),
            (message["id"].as_str().unwrap().to_owned(), "message"),
            (ctx.employee.id.to_string(), "employee"),
            (integration.to_string(), "integration"),
            (delivery["id"].as_str().unwrap().to_owned(), "delivery"),
        ]
        .into_iter()
        .collect();
        let rename = |row: Value| -> Value {
            let Value::Object(fields) = row else {
                panic!("строка — объект");
            };
            fields
                .into_iter()
                .map(|(key, value)| {
                    let value = match value.as_str().and_then(|it| ids.get(it)) {
                        Some(name) => golden["ids"][*name].clone(),
                        None => value,
                    };
                    (key, value)
                })
                .collect()
        };
        assert_eq!(rename(message), golden["messages"]);
        assert_eq!(rename(delivery), golden["message_deliveries"]);
    }

    #[tokio::test]
    async fn send_picks_contact_or_binding_and_writes_nothing_on_error() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let sms = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let disabled = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), false)
            .await;
        let telegram = fixture
            .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;

        let code = |result: Result<(), AppError>| result.unwrap_err().code().to_owned();
        assert_eq!(
            code(send(&db, &ctx, client, sms, None).await),
            "CLIENT_HAS_NO_CONTACT"
        );
        assert_eq!(
            code(send(&db, &ctx, client, disabled, None).await),
            "CHANNEL_DISABLED"
        );
        fixture
            .contact(ctx.org_id, client, ContactType::Telegram, "@client")
            .await;
        assert_eq!(
            code(send(&db, &ctx, client, telegram, None).await),
            "CLIENT_NOT_LINKED"
        );
        let other = db.ctx().await.unwrap();
        let foreign = fixture
            .integration(other.org_id, &MessagingFixture::twilio(), true)
            .await;
        assert_eq!(
            code(send(&db, &ctx, client, foreign, None).await),
            "CHANNEL_NOT_FOUND"
        );
        assert!(deliveries(&db).await.is_empty());
        assert_eq!(conversations(&db).await, 0);

        fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79990001122")
            .await;
        let second = fixture
            .contact(ctx.org_id, client, ContactType::Phone, "+79993334455")
            .await;
        send(&db, &ctx, client, sms, None).await.unwrap();
        send(&db, &ctx, client, sms, Some(second)).await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        channels::link((&ctx).into(), &mut tx, telegram, client, "chat-42")
            .await
            .unwrap();
        tx.commit().await.unwrap();
        send(&db, &ctx, client, telegram, None).await.unwrap();
        let pending = |address: &str| ("PENDING".to_owned(), address.to_owned());
        assert_eq!(
            deliveries(&db).await,
            [
                pending("+79990001122"),
                pending("+79993334455"),
                pending("chat-42")
            ]
        );
        assert_eq!(conversations(&db).await, 1);
    }

    #[tokio::test]
    async fn blank_message_is_rejected() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let sms = fixture
            .integration(ctx.org_id, &MessagingFixture::twilio(), true)
            .await;
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let mut tx = db.pool.begin().await.unwrap();
        let error = send_message(&ctx, &mut tx, client, sms, " \t ", None, sent_at())
            .await
            .unwrap_err();
        assert_eq!(error.code(), "MESSAGE_EMPTY");
    }

    #[tokio::test]
    async fn read_moves_horizon_forward_only_and_checks_client() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fixture = MessagingFixture::new(&db.pool);
        let client = fixture.client(ctx.org_id, "Клиент").await;
        let mut tx = db.pool.begin().await.unwrap();
        mark_conversation_read(&ctx, &mut tx, client, sent_at())
            .await
            .unwrap();
        assert_eq!(
            conversations::by_client((&ctx).into(), &mut tx, client)
                .await
                .unwrap(),
            None
        );
        let conversation = conversations::for_client((&ctx).into(), &mut tx, client)
            .await
            .unwrap();
        mark_conversation_read(&ctx, &mut tx, client, sent_at())
            .await
            .unwrap();
        let earlier = sent_at() - jiff::SignedDuration::from_mins(5);
        mark_conversation_read(&ctx, &mut tx, client, earlier)
            .await
            .unwrap();
        let read: jiff_sqlx::Timestamp = sqlx::query_scalar(
            "SELECT last_read_at FROM conversation_read_state WHERE conversation_id = $1",
        )
        .bind(conversation.id)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(read.to_jiff(), sent_at());
        let foreign = fixture
            .client(db.ctx().await.unwrap().org_id, "Чужой")
            .await;
        for id in [foreign, ClientId::generate()] {
            let error = mark_conversation_read(&ctx, &mut tx, id, sent_at())
                .await
                .unwrap_err();
            assert_eq!(error.code(), "CLIENT_NOT_FOUND");
        }
    }
}
