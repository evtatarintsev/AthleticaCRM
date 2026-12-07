//! Диалоги с клиентами — аналог `domain/conversations` (`DbConversations`, `DbConversation`,
//! `DbConversationReadStates`). Диалог один на клиента и собирает сообщения всех каналов; механика отправки —
//! доставки (`domain::deliveries`).

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, ClientId, ConversationId, EmployeeId, MessageId};
use athletica_core::values::kotlin_trim;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Автор исходящего сообщения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    /// Конкретный сотрудник.
    Employee(EmployeeId),
    /// Система (автоматическая рассылка, приглашение в кабинет).
    System,
}

/// Диалог с клиентом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conversation {
    /// Идентификатор диалога.
    pub id: ConversationId,
}

impl Conversation {
    /// Добавляет исходящее сообщение автора [author] с текстом [body] в момент [now] и возвращает его
    /// идентификатор; пустой текст — `MESSAGE_EMPTY`. Доставки в каналы ставятся отдельно.
    pub async fn append_outbound(
        &self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        author: Author,
        body: &str,
        now: Timestamp,
    ) -> Result<MessageId, AppError> {
        athletica_core::ensure!(
            !kotlin_trim(body).is_empty(),
            "MESSAGE_EMPTY",
            "Сообщение не может быть пустым"
        );
        let (kind, employee_id) = match author {
            Author::Employee(id) => ("EMPLOYEE", Some(id)),
            Author::System => ("SYSTEM", None),
        };
        let id = MessageId::generate();
        sqlx::query(
            "INSERT INTO messages (id, org_id, conversation_id, direction, body, author_kind, author_employee_id, created_at)
             VALUES ($1, $2, $3, 'OUTBOUND', $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(actor.org_id())
        .bind(self.id)
        .bind(body)
        .bind(kind)
        .bind(employee_id)
        .bind(now.to_sqlx())
        .execute(tx)
        .await?;
        Ok(id)
    }

    /// Добавляет входящее сообщение клиента [body], полученное по каналу [received_via] в момент [received_at].
    pub async fn append_inbound(
        &self,
        actor: Actor<'_>,
        tx: &mut PgConnection,
        received_via: ChannelIntegrationId,
        body: &str,
        received_at: Timestamp,
    ) -> Result<MessageId, AppError> {
        let id = MessageId::generate();
        sqlx::query(
            "INSERT INTO messages (id, org_id, conversation_id, direction, body, received_via, created_at)
             VALUES ($1, $2, $3, 'INBOUND', $4, $5, $6)",
        )
        .bind(id)
        .bind(actor.org_id())
        .bind(self.id)
        .bind(body)
        .bind(received_via)
        .bind(received_at.to_sqlx())
        .execute(tx)
        .await?;
        Ok(id)
    }

    /// Обновляет момент последнего сообщения диалога по самому позднему из его сообщений.
    pub async fn touch(&self, actor: Actor<'_>, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE conversations
             SET last_message_at = (SELECT max(created_at) FROM messages WHERE conversation_id = $1)
             WHERE id = $1 AND org_id = $2",
        )
        .bind(self.id)
        .bind(actor.org_id())
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// Диалог клиента [client_id], созданный при первом обращении; единственность — `UNIQUE (org_id, client_id)`.
pub async fn for_client(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<Conversation, AppError> {
    if let Some(existing) = by_client(actor, tx, client_id).await? {
        return Ok(existing);
    }
    sqlx::query(
        "INSERT INTO conversations (id, org_id, client_id)
         VALUES ($1, $2, $3)
         ON CONFLICT (org_id, client_id) DO NOTHING",
    )
    .bind(ConversationId::generate())
    .bind(actor.org_id())
    .bind(client_id)
    .execute(&mut *tx)
    .await?;
    by_client(actor, tx, client_id)
        .await?
        .ok_or_else(|| AppError::Internal(anyhow::anyhow!("диалог клиента не создан")))
}

/// Диалог клиента [client_id] без создания; `None` — диалога ещё нет.
pub async fn by_client(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<Option<Conversation>, AppError> {
    let id: Option<ConversationId> =
        sqlx::query_scalar("SELECT id FROM conversations WHERE client_id = $1 AND org_id = $2")
            .bind(client_id)
            .bind(actor.org_id())
            .fetch_optional(tx)
            .await?;
    Ok(id.map(|id| Conversation { id }))
}

/// Сдвигает горизонт прочтения диалога [conversation_id] на момент [at]; назад горизонт не сдвигается.
pub async fn mark_read(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    conversation_id: ConversationId,
    at: Timestamp,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO conversation_read_state (conversation_id, org_id, last_read_at)
         VALUES ($1, $2, $3)
         ON CONFLICT (conversation_id) DO UPDATE
         SET last_read_at = GREATEST(conversation_read_state.last_read_at, excluded.last_read_at)",
    )
    .bind(conversation_id)
    .bind(ctx.org_id)
    .bind(at.to_sqlx())
    .execute(tx)
    .await?;
    Ok(())
}
