//! Входящие связанных каналов — аналог `domain/inbound` (`DbInboundReceipts`) и `usecases/messaging/Inbound.kt`:
//! приём сырого входящего, автопривязка чата по номеру и ручной разбор («триаж»).
//!
//! Приём и автопривязку вызывает опрос Telegram (`server::workers::telegram`) от имени системы; ручной разбор —
//! сотрудник (`MessagingApi.triageAssign`).

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, ClientId, InboundReceiptId, MessageId};
use i18n::messaging::CHAT_NOT_FOUND;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::client_contacts::{self, PhoneDigits};
use crate::{channels, conversations};

/// Неразобранное сырое входящее.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundReceipt {
    /// Идентификатор записи.
    pub id: InboundReceiptId,
    /// Текст сообщения.
    pub body: String,
    /// Момент получения.
    pub received_at: Timestamp,
}

/// Записывает входящее [body] с адреса [from_address] интеграции [integration_id], полученное в момент [now],
/// в состоянии `UNRESOLVED`.
pub async fn record(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    from_address: &str,
    body: &str,
    now: Timestamp,
) -> Result<InboundReceipt, AppError> {
    let id = InboundReceiptId::generate();
    sqlx::query(
        "INSERT INTO inbound_receipts (id, org_id, integration_id, from_address, body, state, received_at)
         VALUES ($1, $2, $3, $4, $5, 'UNRESOLVED', $6)",
    )
    .bind(id)
    .bind(actor.org_id())
    .bind(integration_id)
    .bind(from_address)
    .bind(body)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(InboundReceipt {
        id,
        body: body.to_owned(),
        received_at: now,
    })
}

/// Неразобранные входящие с адреса [from_address] интеграции [integration_id] в порядке получения; строки
/// блокируются до конца транзакции, чтобы параллельный разбор не перенёс их дважды.
pub async fn unresolved_from(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    from_address: &str,
) -> Result<Vec<InboundReceipt>, AppError> {
    let rows: Vec<(InboundReceiptId, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT id, body, received_at
         FROM inbound_receipts
         WHERE integration_id = $1 AND from_address = $2 AND org_id = $3 AND state = 'UNRESOLVED'
         ORDER BY received_at, id
         FOR UPDATE",
    )
    .bind(integration_id)
    .bind(from_address)
    .bind(actor.org_id())
    .fetch_all(tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, body, received_at)| InboundReceipt {
            id,
            body,
            received_at: received_at.to_jiff(),
        })
        .collect())
}

/// Помечает входящее [id] разобранным с порождённым сообщением [message_id]; уже разобрано, в том числе
/// параллельно, — `RECEIPT_ALREADY_RESOLVED` (условный `UPDATE`).
pub async fn mark_resolved(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    id: InboundReceiptId,
    message_id: MessageId,
) -> Result<(), AppError> {
    let updated = sqlx::query(
        "UPDATE inbound_receipts
         SET state = 'RESOLVED', resolved_message_id = $2
         WHERE id = $1 AND org_id = $3 AND state = 'UNRESOLVED'",
    )
    .bind(id)
    .bind(message_id)
    .bind(actor.org_id())
    .execute(tx)
    .await?
    .rows_affected();
    athletica_core::ensure!(
        updated != 0,
        "RECEIPT_ALREADY_RESOLVED",
        "Входящее уже разобрано"
    );
    Ok(())
}

/// Принимает входящее [body] с адреса [from_address] в момент [now]: пишет сырую запись, и если чат привязан —
/// переносит её в беседу клиента, а связку отмечает последней активной. Возвращает клиента или `None`.
pub async fn receive_inbound(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    from_address: &str,
    body: &str,
    now: Timestamp,
) -> Result<Option<ClientId>, AppError> {
    let receipt = record(actor, tx, integration_id, from_address, body, now).await?;
    let Some(client_id) = channels::client_for(actor, tx, integration_id, from_address).await?
    else {
        return Ok(None);
    };
    let conversation = conversations::for_client(actor, tx, client_id).await?;
    let message = conversation
        .append_inbound(
            actor,
            tx,
            integration_id,
            &receipt.body,
            receipt.received_at,
        )
        .await?;
    conversation.touch(actor, tx).await?;
    mark_resolved(actor, tx, receipt.id, message).await?;
    channels::touch_inbound(actor, tx, integration_id, from_address).await?;
    Ok(Some(client_id))
}

/// Привязывает чат [address] к клиенту [client_id] и переносит в его беседу все неразобранные входящие чата в
/// порядке получения. `CHAT_ALREADY_LINKED` — чат уже привязан; `NOT_FOUND` — клиента нет в организации.
pub async fn link_chat(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
    client_id: ClientId,
) -> Result<(), AppError> {
    channels::link(actor, tx, integration_id, client_id, address).await?;
    let pending = unresolved_from(actor, tx, integration_id, address).await?;
    if pending.is_empty() {
        return Ok(());
    }
    let conversation = conversations::for_client(actor, tx, client_id).await?;
    for receipt in pending {
        let message = conversation
            .append_inbound(
                actor,
                tx,
                integration_id,
                &receipt.body,
                receipt.received_at,
            )
            .await?;
        mark_resolved(actor, tx, receipt.id, message).await?;
    }
    conversation.touch(actor, tx).await?;
    channels::touch_inbound(actor, tx, integration_id, address).await
}

/// Итог автопривязки чата по присланному номеру.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneLinkResult {
    /// Чат привязан к клиенту.
    Linked(ClientId),
    /// Чат был привязан раньше.
    AlreadyLinked,
    /// Однозначного совпадения нет — чат ждёт ручного разбора.
    NotMatched,
}

/// Автопривязка по номеру [raw_phone], который чат [address] прислал о себе: совпал без учёта форматирования
/// ровно с одним клиентом организации и чат не привязан — чат привязывается вместе с накопленными сообщениями.
pub async fn link_chat_by_phone(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
    raw_phone: &str,
) -> Result<PhoneLinkResult, AppError> {
    if channels::client_for(actor, tx, integration_id, address)
        .await?
        .is_some()
    {
        return Ok(PhoneLinkResult::AlreadyLinked);
    }
    let Some(phone) = PhoneDigits::from(raw_phone) else {
        return Ok(PhoneLinkResult::NotMatched);
    };
    let [candidate] = client_contacts::clients_by_phone(actor, tx, &phone).await?[..] else {
        return Ok(PhoneLinkResult::NotMatched);
    };
    link_chat(actor, tx, integration_id, address, candidate).await?;
    Ok(PhoneLinkResult::Linked(candidate))
}

/// Ручной разбор: сотрудник привязывает чат [address] к клиенту [client_id]. Чата или клиента нет в
/// организации — `NOT_FOUND`; чат уже привязан, в том числе параллельно, — `CHAT_ALREADY_LINKED`.
pub async fn assign_chat(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
    client_id: ClientId,
) -> Result<(), AppError> {
    let actor: Actor<'_> = ctx.into();
    let known = channels::chat_by_address(actor, tx, integration_id, address)
        .await?
        .is_some()
        || !unresolved_from(actor, tx, integration_id, address)
            .await?
            .is_empty()
        || channels::client_for(actor, tx, integration_id, address)
            .await?
            .is_some();
    athletica_core::ensure!(known, "NOT_FOUND", CHAT_NOT_FOUND.get(ctx.lang));
    link_chat(actor, tx, integration_id, address, client_id).await
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::ContactType;
    use athletica_core::ids::OrgId;
    use athletica_core::testing::TestDb;
    use jiff::ToSpan;

    use super::*;
    use crate::org;
    use crate::testing::MessagingFixture;

    /// Организация с ботом и клиентом Ивановым; входящие — от имени системы, как опрос Telegram.
    struct Inbox {
        db: TestDb,
        ctx: EmployeeCtx,
        integration: ChannelIntegrationId,
        client: ClientId,
    }

    impl Inbox {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            let fixture = MessagingFixture::new(&db.pool);
            let integration = fixture
                .integration(ctx.org_id, &MessagingFixture::telegram("1:t"), true)
                .await;
            let client = fixture.client(ctx.org_id, "Иванов Пётр").await;
            Self {
                db,
                ctx,
                integration,
                client,
            }
        }

        fn fixture(&self) -> MessagingFixture<'_> {
            MessagingFixture::new(&self.db.pool)
        }

        /// Входящее [body] с адреса [address]; каждое следующее — на секунду позже предыдущего.
        async fn receive(&self, address: &str, body: &str) -> Option<ClientId> {
            let mut tx = self.db.pool.begin().await.unwrap();
            let system = org::system_ctx(&mut tx, self.ctx.org_id).await.unwrap();
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inbound_receipts")
                .fetch_one(&mut *tx)
                .await
                .unwrap();
            let now = Timestamp::from_second(1_800_000_000).unwrap() + count.seconds();
            let client = receive_inbound(
                (&system).into(),
                &mut tx,
                self.integration,
                address,
                body,
                now,
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
            client
        }

        async fn link_by_phone(&self, address: &str, phone: &str) -> PhoneLinkResult {
            let mut tx = self.db.pool.begin().await.unwrap();
            let system = org::system_ctx(&mut tx, self.ctx.org_id).await.unwrap();
            let result =
                link_chat_by_phone((&system).into(), &mut tx, self.integration, address, phone)
                    .await
                    .unwrap();
            tx.commit().await.unwrap();
            result
        }

        async fn assign(&self, address: &str, client: ClientId) -> Result<(), AppError> {
            let mut tx = self.db.pool.begin().await?;
            assign_chat(&self.ctx, &mut tx, self.integration, address, client).await?;
            tx.commit().await?;
            Ok(())
        }

        async fn inbound_bodies(&self, client: ClientId) -> Vec<String> {
            sqlx::query_scalar(
                "SELECT m.body FROM messages m JOIN conversations c ON c.id = m.conversation_id
                 WHERE c.client_id = $1 AND m.direction = 'INBOUND' ORDER BY m.created_at, m.id",
            )
            .bind(client)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
        }

        async fn unresolved(&self) -> i64 {
            sqlx::query_scalar(
                "SELECT count(*) FROM inbound_receipts WHERE integration_id = $1 AND state = 'UNRESOLVED'",
            )
            .bind(self.integration)
            .fetch_one(&self.db.pool)
            .await
            .unwrap()
        }

        async fn bound(&self, address: &str) -> Option<ClientId> {
            sqlx::query_scalar(
                "SELECT client_id FROM channel_bindings WHERE integration_id = $1 AND address = $2",
            )
            .bind(self.integration)
            .bind(address)
            .fetch_optional(&self.db.pool)
            .await
            .unwrap()
        }

        async fn phone(&self, org_id: OrgId, client: ClientId, phone: &str) {
            self.fixture()
                .contact(org_id, client, ContactType::Phone, phone)
                .await;
        }

        async fn bind(&self, client: ClientId, address: &str) {
            let mut tx = self.db.pool.begin().await.unwrap();
            channels::link(
                (&self.ctx).into(),
                &mut tx,
                self.integration,
                client,
                address,
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
        }
    }

    #[tokio::test]
    async fn linked_chat_goes_to_conversation_unknown_to_queue() {
        let inbox = Inbox::new().await;
        inbox.bind(inbox.client, "chat-linked").await;
        assert_eq!(
            inbox
                .receive("chat-linked", "Можно перенести занятие?")
                .await,
            Some(inbox.client)
        );
        assert_eq!(inbox.receive("chat-new", "Привет").await, None);
        assert_eq!(
            inbox.inbound_bodies(inbox.client).await,
            ["Можно перенести занятие?"]
        );
        assert_eq!(inbox.unresolved().await, 1);
    }

    #[tokio::test]
    async fn manual_link_moves_pending_in_order_and_next_goes_straight() {
        let inbox = Inbox::new().await;
        inbox.receive("chat-1", "первое").await;
        inbox.receive("chat-1", "второе").await;
        inbox.assign("chat-1", inbox.client).await.unwrap();
        assert_eq!(inbox.unresolved().await, 0);
        assert_eq!(inbox.receive("chat-1", "третье").await, Some(inbox.client));
        assert_eq!(
            inbox.inbound_bodies(inbox.client).await,
            ["первое", "второе", "третье"]
        );
    }

    #[tokio::test]
    async fn phone_links_only_single_match_in_own_org() {
        let inbox = Inbox::new().await;
        let other_org = inbox.db.ctx().await.unwrap().org_id;
        let foreign = inbox.fixture().client(other_org, "Чужой").await;
        inbox.phone(other_org, foreign, "+79001234567").await;
        assert_eq!(
            inbox.link_by_phone("chat-1", "+79001234567").await,
            PhoneLinkResult::NotMatched
        );
        inbox
            .phone(inbox.ctx.org_id, inbox.client, "+79001234567")
            .await;
        inbox.receive("chat-1", "Здравствуйте").await;
        assert_eq!(
            inbox.link_by_phone("chat-1", "8 (900) 123-45-67").await,
            PhoneLinkResult::Linked(inbox.client)
        );
        assert_eq!(inbox.inbound_bodies(inbox.client).await, ["Здравствуйте"]);
        assert_eq!(inbox.bound("chat-1").await, Some(inbox.client));
        assert_eq!(
            inbox.link_by_phone("chat-1", "+79001234567").await,
            PhoneLinkResult::AlreadyLinked
        );
        assert_eq!(
            inbox.link_by_phone("chat-2", "+79990000000").await,
            PhoneLinkResult::NotMatched
        );
        let second = inbox.fixture().client(inbox.ctx.org_id, "Иванова").await;
        inbox.phone(inbox.ctx.org_id, second, "89001234567").await;
        assert_eq!(
            inbox.link_by_phone("chat-3", "+79001234567").await,
            PhoneLinkResult::NotMatched
        );
        assert_eq!(inbox.bound("chat-3").await, None);
    }

    #[tokio::test]
    async fn concurrent_assign_of_one_chat_lets_one_through() {
        let inbox = Inbox::new().await;
        let other = inbox.fixture().client(inbox.ctx.org_id, "Сидоров").await;
        inbox.receive("chat-1", "Привет").await;
        let (first, second) = tokio::join!(
            inbox.assign("chat-1", inbox.client),
            inbox.assign("chat-1", other)
        );
        let results = [first, second];
        assert_eq!(results.iter().filter(|it| it.is_ok()).count(), 1);
        let error = results.into_iter().find_map(Result::err).unwrap();
        assert_eq!(error.code(), "CHAT_ALREADY_LINKED");
        let winner = inbox.bound("chat-1").await.unwrap();
        assert_eq!(inbox.inbound_bodies(winner).await, ["Привет"]);
    }

    #[tokio::test]
    async fn assign_rejects_linked_unknown_chat_and_foreign_client() {
        let inbox = Inbox::new().await;
        inbox.bind(inbox.client, "chat-1").await;
        inbox.receive("chat-2", "С другого телефона").await;
        inbox.assign("chat-2", inbox.client).await.unwrap();
        assert_eq!(inbox.bound("chat-2").await, Some(inbox.client));
        let other = inbox.fixture().client(inbox.ctx.org_id, "Сидоров").await;
        let error = inbox.assign("chat-1", other).await.unwrap_err();
        assert_eq!(error.code(), "CHAT_ALREADY_LINKED");
        let foreign = inbox
            .fixture()
            .client(inbox.db.ctx().await.unwrap().org_id, "Чужой")
            .await;
        inbox.receive("chat-3", "Привет").await;
        for (address, client) in [("chat-unknown", inbox.client), ("chat-3", foreign)] {
            let error = inbox.assign(address, client).await.unwrap_err();
            assert_eq!(error.code(), "NOT_FOUND", "{address}");
        }
    }
}
