//! Переписка с клиентами — аналог `read/messaging` (`DbConversationView`, `DbClientChannelsView`, `DbInboxView`,
//! `DbTriageChatView`).

use api::generated::models::{
    ChannelProviderSchema, ClientChannelSchema, ClientChannelsResponse, ClientContactSchema,
    ConversationResponse, DeliverySchema, InboxCounterResponse, InboxFilterSchema, InboxItemSchema,
    InboxItemSchemaClient, InboxItemSchemaUnresolved, InboxListResponse, MessageSchema,
    MessageSchemaInbound, MessageSchemaOutbound, TriageChatMessagesResponse, TriageMessageSchema,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::enums::{db_code, from_db_code};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    ChannelIntegrationId, ClientContactId, ClientId, EmployeeId, InboundReceiptId, MessageId,
};
use athletica_core::messaging::ChannelConfig;
use athletica_core::time::Instant;
use sqlx::PgConnection;
use sqlx::types::Json;

/// Строка сообщения диалога: id, направление, текст, канал входящего, момент, автор-сотрудник, доставки.
type MessageRow = (
    MessageId,
    String,
    String,
    Option<ChannelIntegrationId>,
    jiff_sqlx::Timestamp,
    Option<EmployeeId>,
    Json<Vec<DeliverySchema>>,
);

/// Сообщения диалога с клиентом [client_id] в хронологическом порядке; у исходящих — доставки по каналам
/// (`DELIVERED` и прочие конечные состояния показываются как `FAILED` с текстом ошибки). Диалога нет — пусто.
pub async fn conversation(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<ConversationResponse, AppError> {
    let rows: Vec<MessageRow> = sqlx::query_as(
        "SELECT m.id, m.direction, m.body, m.received_via, m.created_at,
                CASE WHEN m.author_kind = 'EMPLOYEE' THEN m.author_employee_id END AS author_employee_id,
                COALESCE((
                    SELECT jsonb_agg(jsonb_build_object(
                        'channelIntegrationId', d.channel_integration_id,
                        'state', CASE WHEN d.state IN ('PENDING', 'SENT') THEN d.state ELSE 'FAILED' END,
                        'errorMessage', CASE WHEN d.state NOT IN ('PENDING', 'SENT')
                                            THEN COALESCE(d.error_message, '') END
                    ) ORDER BY d.created_at, d.id)
                    FROM message_deliveries d
                    WHERE d.message_id = m.id AND d.org_id = m.org_id
                ), '[]'::jsonb) AS deliveries
         FROM conversations c
         JOIN messages m ON m.conversation_id = c.id AND m.org_id = c.org_id
         WHERE c.org_id = $1 AND c.client_id = $2
         ORDER BY m.created_at, m.id",
    )
    .bind(ctx.org_id)
    .bind(client_id)
    .fetch_all(conn)
    .await?;
    let messages = rows
        .into_iter()
        .map(
            |(id, direction, body, received_via, created_at, author, Json(deliveries))| {
                let created_at = Instant(created_at.to_jiff()).to_string();
                Ok(match direction.as_str() {
                    "OUTBOUND" => MessageSchema::Outbound(MessageSchemaOutbound {
                        id,
                        body,
                        created_at,
                        author_employee_id: author,
                        deliveries,
                    }),
                    "INBOUND" => MessageSchema::Inbound(MessageSchemaInbound {
                        id,
                        body,
                        created_at,
                        received_via: present(received_via)?,
                    }),
                    other => {
                        return Err(AppError::Internal(anyhow::anyhow!(
                            "Неизвестное направление сообщения {other}"
                        )));
                    }
                })
            },
        )
        .collect::<Result<_, AppError>>()?;
    Ok(ConversationResponse {
        client_id,
        messages,
    })
}

/// Строка «канал × контакт»: id, имя, настройки, связка клиента и контакт (`None` — контактов нет).
#[derive(sqlx::FromRow)]
struct ChannelContactRow {
    /// Идентификатор интеграции.
    id: ChannelIntegrationId,
    /// Отображаемое имя канала.
    name: String,
    /// Настройки вида канала: нужны только для адресации и провайдера.
    config: String,
    /// Есть ли у клиента связка с каналом.
    linked: bool,
    /// Идентификатор контакта.
    contact_id: Option<ClientContactId>,
    /// Тип контакта.
    contact_type: Option<String>,
    /// Значение контакта.
    contact_value: Option<String>,
    /// Комментарий к контакту.
    contact_label: Option<String>,
    /// Основной контакт своего типа.
    contact_is_primary: Option<bool>,
}

/// Включённые каналы организации для клиента [client_id]: доступен ли канал и какими контактами клиента в нём
/// можно писать. Правило решает адресация вида канала ([`ChannelConfig::addressing`]) — та же, что у отправки.
pub async fn client_channels(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<ClientChannelsResponse, AppError> {
    let rows: Vec<ChannelContactRow> = sqlx::query_as(
        "SELECT ci.id, ci.name, ci.config::text AS config,
                EXISTS (
                    SELECT 1 FROM channel_bindings b
                    WHERE b.integration_id = ci.id AND b.client_id = $2 AND b.org_id = $1
                ) AS linked,
                cc.id AS contact_id, cc.type AS contact_type, cc.value AS contact_value,
                cc.label AS contact_label, cc.is_primary AS contact_is_primary
         FROM channel_integrations ci
         LEFT JOIN client_contacts cc ON cc.org_id = $1 AND cc.client_id = $2
         WHERE ci.org_id = $1 AND ci.enabled
         ORDER BY ci.created_at, ci.id, cc.position",
    )
    .bind(ctx.org_id)
    .bind(client_id)
    .fetch_all(conn)
    .await?;
    let mut channels: Vec<(ChannelContactRow, Vec<ClientContactSchema>)> = Vec::new();
    for row in rows {
        let contact = match row.contact_id {
            Some(id) => Some(ClientContactSchema {
                id,
                r#type: from_db_code(&present(row.contact_type.clone())?)?,
                value: present(row.contact_value.clone())?,
                label: row.contact_label.clone(),
                is_primary: present(row.contact_is_primary)?,
            }),
            None => None,
        };
        match channels.last_mut() {
            Some((last, contacts)) if last.id == row.id => contacts.extend(contact),
            _ => channels.push((row, contact.into_iter().collect())),
        }
    }
    let channels = channels
        .into_iter()
        .map(|(row, contacts)| {
            let config = ChannelConfig::from_json(&row.config)?;
            let addressing = config.addressing();
            let contacts: Vec<ClientContactSchema> = contacts
                .into_iter()
                .filter(|it| addressing.accepts(it.r#type))
                .collect();
            Ok(ClientChannelSchema {
                id: row.id,
                name: row.name,
                provider: provider(&config),
                available: addressing.reachable(!contacts.is_empty(), row.linked),
                contacts,
            })
        })
        .collect::<Result<_, AppError>>()?;
    Ok(ClientChannelsResponse { channels })
}

/// Провайдер канала для подписи в интерфейсе.
fn provider(config: &ChannelConfig) -> ChannelProviderSchema {
    match config {
        ChannelConfig::SmscSms { .. } => ChannelProviderSchema::SmscSms,
        ChannelConfig::SmsAeroSms { .. } => ChannelProviderSchema::SmsAeroSms,
        ChannelConfig::TelegramBot { .. } => ChannelProviderSchema::TelegramBot,
        ChannelConfig::TwilioSms { .. } => ChannelProviderSchema::TwilioSms,
    }
}

/// Вид записи «беседа клиента» в колонке `kind`.
const KIND_CLIENT: &str = "client";

/// Общая часть запросов «Входящих»: неразобранные чаты (`unresolved`), беседы клиентов с сообщениями (`conv`)
/// и их объединение по ключам (`items`) под фильтром `$2`; `$1` — организация.
const ITEMS_CTE: &str = "WITH unresolved AS (
    SELECT r.integration_id, r.from_address, ci.name AS channel_name,
           count(*) AS unresolved_count,
           max(r.received_at) AS last_at,
           (array_agg(r.body ORDER BY r.received_at DESC, r.id DESC))[1] AS last_body
    FROM inbound_receipts r
    JOIN channel_integrations ci ON ci.id = r.integration_id AND ci.org_id = $1
    WHERE r.org_id = $1 AND r.state = 'UNRESOLVED'
    GROUP BY r.integration_id, r.from_address, ci.name
),
conv AS (
    SELECT c.id, c.client_id, c.last_message_at, rs.last_read_at
    FROM conversations c
    LEFT JOIN conversation_read_state rs ON rs.conversation_id = c.id
    WHERE c.org_id = $1
      AND c.last_message_at IS NOT NULL
),
items AS (
    SELECT 'client' AS kind, conv.id AS conversation_id,
           NULL::uuid AS integration_id, NULL::text AS address, conv.last_message_at AS last_at
    FROM conv
    WHERE CAST($2 AS text) <> 'UNRESOLVED'
      AND (
          CAST($2 AS text) <> 'UNREAD'
          OR EXISTS (
              SELECT 1 FROM messages m
              WHERE m.conversation_id = conv.id
                AND m.direction = 'INBOUND'
                AND m.created_at > COALESCE(conv.last_read_at, 'epoch'::timestamptz)
          )
      )
    UNION ALL
    SELECT 'unresolved', NULL::uuid, integration_id, from_address, last_at
    FROM unresolved
)";

/// Строка страницы «Входящих»: поля беседы клиента или неразобранного чата — по виду [`InboxRow::kind`].
#[derive(sqlx::FromRow)]
struct InboxRow {
    /// Вид записи: `client` или `unresolved`.
    kind: String,
    /// Момент последнего сообщения.
    last_at: jiff_sqlx::Timestamp,
    /// Клиент беседы.
    client_id: Option<ClientId>,
    /// Имя клиента беседы.
    client_name: Option<String>,
    /// Текст последнего сообщения беседы.
    last_message_body: Option<String>,
    /// Направление последнего сообщения беседы.
    last_message_direction: Option<String>,
    /// Непрочитанные входящие беседы.
    unread: Option<i64>,
    /// Канал неразобранного чата.
    integration_id: Option<ChannelIntegrationId>,
    /// Адрес неразобранного чата.
    from_address: Option<String>,
    /// Имя канала неразобранного чата.
    channel_name: Option<String>,
    /// Число неразобранных сообщений чата.
    unresolved_count: Option<i64>,
    /// Текст последнего неразобранного сообщения.
    last_body: Option<String>,
    /// Отображаемое имя собеседника в чате.
    display_name: String,
    /// Имя пользователя собеседника.
    username: Option<String>,
    /// Телефон собеседника.
    phone: Option<String>,
}

/// Страница «Входящих» организации: беседы клиентов и неразобранные чаты в одной ленте, свежие первыми, под
/// фильтром [filter]; [limit] и [offset] уже нормализованы маршрутом. Последнее сообщение и непрочитанное
/// считаются только для строк страницы.
pub async fn inbox_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    filter: InboxFilterSchema,
    limit: i32,
    offset: i32,
) -> Result<InboxListResponse, AppError> {
    let total = inbox_count(ctx, conn, filter).await?;
    if total == 0 {
        return Ok(InboxListResponse {
            items: Vec::new(),
            total: 0,
        });
    }
    let rows: Vec<InboxRow> = sqlx::query_as(&format!(
        "{ITEMS_CTE},
         page AS (
             SELECT * FROM items
             ORDER BY last_at DESC, conversation_id, integration_id, address
             LIMIT $3 OFFSET $4
         )
         SELECT p.kind, p.last_at,
                cl.id AS client_id, cl.name AS client_name,
                lm.body AS last_message_body, lm.direction AS last_message_direction,
                un.unread,
                u.integration_id, u.from_address, u.channel_name, u.unresolved_count, u.last_body,
                COALESCE(cc.display_name, '') AS display_name, cc.username, cc.phone
         FROM page p
         LEFT JOIN conv ON conv.id = p.conversation_id
         LEFT JOIN clients cl ON cl.id = conv.client_id
         LEFT JOIN LATERAL (
             SELECT m.body, m.direction
             FROM messages m
             WHERE m.conversation_id = p.conversation_id
             ORDER BY m.created_at DESC, m.id DESC
             LIMIT 1
         ) lm ON true
         LEFT JOIN LATERAL (
             SELECT count(*) AS unread
             FROM messages m
             WHERE m.conversation_id = p.conversation_id
               AND m.direction = 'INBOUND'
               AND m.created_at > COALESCE(conv.last_read_at, 'epoch'::timestamptz)
         ) un ON true
         LEFT JOIN unresolved u ON u.integration_id = p.integration_id AND u.from_address = p.address
         LEFT JOIN channel_chats cc ON cc.integration_id = p.integration_id AND cc.address = p.address
         ORDER BY p.last_at DESC, p.conversation_id, p.integration_id, p.address"
    ))
    .bind(ctx.org_id)
    .bind(db_code(filter))
    .bind(limit)
    .bind(offset)
    .fetch_all(conn)
    .await?;
    let items = rows
        .into_iter()
        .map(inbox_item)
        .collect::<Result<_, AppError>>()?;
    Ok(InboxListResponse { items, total })
}

/// Число записей «Входящих», требующих внимания: беседы с непрочитанным и неразобранные чаты.
pub async fn inbox_counter(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
) -> Result<InboxCounterResponse, AppError> {
    Ok(InboxCounterResponse {
        count: inbox_count(ctx, conn, InboxFilterSchema::Unread).await?,
    })
}

/// Число записей «Входящих» под фильтром [filter].
async fn inbox_count(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    filter: InboxFilterSchema,
) -> Result<i32, AppError> {
    let total: i64 =
        sqlx::query_scalar(&format!("{ITEMS_CTE}\nSELECT count(*) AS total FROM items"))
            .bind(ctx.org_id)
            .bind(db_code(filter))
            .fetch_one(conn)
            .await?;
    Ok(count(total))
}

/// Запись «Входящих» из строки выборки.
fn inbox_item(row: InboxRow) -> Result<InboxItemSchema, AppError> {
    let last_message_at = Instant(row.last_at.to_jiff()).to_string();
    Ok(if row.kind == KIND_CLIENT {
        InboxItemSchema::Client(InboxItemSchemaClient {
            client_id: present(row.client_id)?,
            client_name: present(row.client_name)?,
            last_message_body: present(row.last_message_body)?,
            last_message_at,
            last_message_direction: from_db_code(&present(row.last_message_direction)?)?,
            unread_count: count(present(row.unread)?),
        })
    } else {
        InboxItemSchema::Unresolved(InboxItemSchemaUnresolved {
            integration_id: present(row.integration_id)?,
            channel_name: present(row.channel_name)?,
            address: present(row.from_address)?,
            display_name: row.display_name,
            username: row.username,
            phone: row.phone,
            unresolved_count: count(present(row.unresolved_count)?),
            last_message_body: present(row.last_body)?,
            last_message_at,
        })
    })
}

/// Неразобранные сообщения чата [address] канала [integration_id] организации в порядке получения.
pub async fn triage_chat(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    integration_id: ChannelIntegrationId,
    address: &str,
) -> Result<TriageChatMessagesResponse, AppError> {
    let rows: Vec<(InboundReceiptId, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT id, body, received_at
         FROM inbound_receipts
         WHERE org_id = $1 AND integration_id = $2 AND from_address = $3 AND state = 'UNRESOLVED'
         ORDER BY received_at, id",
    )
    .bind(ctx.org_id)
    .bind(integration_id)
    .bind(address)
    .fetch_all(conn)
    .await?;
    Ok(TriageChatMessagesResponse {
        messages: rows
            .into_iter()
            .map(|(id, body, received_at)| TriageMessageSchema {
                id,
                body,
                received_at: Instant(received_at.to_jiff()).to_string(),
            })
            .collect(),
    })
}

/// Значение колонки, которая для записи этого вида заполнена всегда; `NULL` — ошибка сервера, как `asString`.
fn present<T>(value: Option<T>) -> Result<T, AppError> {
    value.ok_or_else(|| AppError::Internal(anyhow::anyhow!("Пустая колонка в строке проекции")))
}

/// Счётчик `count(*)` в поле `int32` ответа (`toInt()` в Kotlin).
fn count(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тестовая фикстура")]
mod tests {
    use athletica_core::enums::ContactType;
    use athletica_core::ids::{ChannelBindingId, ConversationId, OrgId};
    use athletica_core::testing::TestDb;
    use jiff::{SignedDuration, Timestamp};
    use jiff_sqlx::ToSqlx;

    use super::*;
    use api::generated::models::{DeliveryStateSchema, InboxMessageDirectionSchema};

    /// Настройки SMS-канала SMSC.
    const SMS: &str = r#"{"type":"smsc_sms","login":"l","password":"p"}"#;
    /// Настройки Telegram-бота.
    const BOT: &str = r#"{"type":"telegram_bot","botToken":"1:t","botUsername":"club_bot"}"#;

    /// Организация теста с клиентами, каналами и перепиской, вставленными SQL.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            Self { db, ctx }
        }

        async fn integration(
            &self,
            org: OrgId,
            name: &str,
            config: &str,
            enabled: bool,
        ) -> ChannelIntegrationId {
            let id = ChannelIntegrationId::generate();
            sqlx::query("INSERT INTO channel_integrations (id, org_id, name, config, enabled) VALUES ($1, $2, $3, $4::jsonb, $5)")
                .bind(id)
                .bind(org)
                .bind(name)
                .bind(config)
                .bind(enabled)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn client(&self, org: OrgId, name: &str) -> ClientId {
            let id = ClientId::generate();
            sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE'::gender)")
                .bind(id)
                .bind(org)
                .bind(name)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn contact(
            &self,
            client: ClientId,
            kind: ContactType,
            value: &str,
            label: Option<&str>,
            primary: bool,
        ) {
            sqlx::query(
                "INSERT INTO client_contacts (id, org_id, client_id, type, value, label, is_primary, position)
                 VALUES ($1, $2, $3, $4, $5, $6,
                         $7 OR NOT EXISTS (SELECT 1 FROM client_contacts WHERE client_id = $3 AND type = $4),
                         (SELECT count(*) FROM client_contacts WHERE client_id = $3))",
            )
            .bind(ClientContactId::generate())
            .bind(self.ctx.org_id)
            .bind(client)
            .bind(db_code(kind))
            .bind(value)
            .bind(label)
            .bind(primary)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        async fn binding(
            &self,
            integration: ChannelIntegrationId,
            client: ClientId,
            address: &str,
        ) {
            sqlx::query("INSERT INTO channel_bindings (id, org_id, integration_id, client_id, address) VALUES ($1, $2, $3, $4, $5)")
                .bind(ChannelBindingId::generate())
                .bind(self.ctx.org_id)
                .bind(integration)
                .bind(client)
                .bind(address)
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        /// Диалог клиента [client]; `last_message_at` обновляется по сообщениям, как `touch`.
        async fn conversation(&self, client: ClientId) -> ConversationId {
            sqlx::query(
                "INSERT INTO conversations (id, org_id, client_id) VALUES ($1, $2, $3)
                 ON CONFLICT (org_id, client_id) DO NOTHING",
            )
            .bind(ConversationId::generate())
            .bind(self.ctx.org_id)
            .bind(client)
            .execute(&self.db.pool)
            .await
            .unwrap();
            sqlx::query_scalar("SELECT id FROM conversations WHERE client_id = $1")
                .bind(client)
                .fetch_one(&self.db.pool)
                .await
                .unwrap()
        }

        /// Сообщение [direction] клиенту [client] в момент [at]; входящие — через канал [via].
        async fn message(
            &self,
            client: ClientId,
            direction: &str,
            body: &str,
            at: Timestamp,
            via: Option<ChannelIntegrationId>,
        ) -> MessageId {
            let conversation = self.conversation(client).await;
            let id = MessageId::generate();
            let author = (direction == "OUTBOUND").then_some("EMPLOYEE");
            let employee = author.map(|_| self.ctx.employee.id);
            sqlx::query(
                "INSERT INTO messages (id, org_id, conversation_id, direction, body, author_kind, author_employee_id, received_via, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(conversation)
            .bind(direction)
            .bind(body)
            .bind(author)
            .bind(employee)
            .bind(via)
            .bind(at.to_sqlx())
            .execute(&self.db.pool)
            .await
            .unwrap();
            sqlx::query("UPDATE conversations SET last_message_at = (SELECT max(created_at) FROM messages WHERE conversation_id = $1) WHERE id = $1")
                .bind(conversation)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn read_up_to(&self, client: ClientId, at: Timestamp) {
            let conversation = self.conversation(client).await;
            sqlx::query("INSERT INTO conversation_read_state (conversation_id, org_id, last_read_at) VALUES ($1, $2, $3)")
                .bind(conversation)
                .bind(self.ctx.org_id)
                .bind(at.to_sqlx())
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        async fn receipt(
            &self,
            org: OrgId,
            integration: ChannelIntegrationId,
            address: &str,
            body: &str,
            at: Timestamp,
        ) {
            sqlx::query(
                "INSERT INTO inbound_receipts (id, org_id, integration_id, from_address, body, received_at)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(InboundReceiptId::generate())
            .bind(org)
            .bind(integration)
            .bind(address)
            .bind(body)
            .bind(at.to_sqlx())
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        async fn inbox(
            &self,
            filter: InboxFilterSchema,
            limit: i32,
            offset: i32,
        ) -> InboxListResponse {
            let mut conn = self.db.pool.acquire().await.unwrap();
            inbox_list(&self.ctx, &mut conn, filter, limit, offset)
                .await
                .unwrap()
        }

        async fn labels(&self, filter: InboxFilterSchema) -> Vec<String> {
            self.inbox(filter, 50, 0)
                .await
                .items
                .iter()
                .map(label)
                .collect()
        }

        async fn counter(&self) -> i32 {
            let mut conn = self.db.pool.acquire().await.unwrap();
            inbox_counter(&self.ctx, &mut conn).await.unwrap().count
        }

        async fn channels(&self, client: ClientId) -> Vec<ClientChannelSchema> {
            let mut conn = self.db.pool.acquire().await.unwrap();
            client_channels(&self.ctx, &mut conn, client)
                .await
                .unwrap()
                .channels
        }
    }

    fn label(item: &InboxItemSchema) -> String {
        match item {
            InboxItemSchema::Client(it) => it.client_name.clone(),
            InboxItemSchema::Unresolved(it) => format!("chat:{}", it.address),
        }
    }

    fn minutes_ago(minutes: i64) -> Timestamp {
        "2026-12-07T10:00:00Z".parse::<Timestamp>().unwrap() - SignedDuration::from_mins(minutes)
    }

    #[tokio::test]
    async fn conversation_shows_messages_with_deliveries_in_order() {
        let fx = Fixture::new().await;
        let sms = fx.integration(fx.ctx.org_id, "SMS", SMS, true).await;
        let client = fx.client(fx.ctx.org_id, "Иванов").await;
        fx.message(client, "INBOUND", "Привет", minutes_ago(2), Some(sms))
            .await;
        let outbound = fx
            .message(client, "OUTBOUND", "Ждём вас", minutes_ago(1), None)
            .await;
        for (state, error) in [
            ("PENDING", None),
            ("DELIVERED", None),
            ("FAILED", Some("нет связи")),
        ] {
            sqlx::query(
                "INSERT INTO message_deliveries (id, org_id, message_id, channel_integration_id, recipient_address, state, error_message)
                 VALUES ($1, $2, $3, $4, '+7', $5, $6)",
            )
            .bind(athletica_core::ids::DeliveryId::generate())
            .bind(fx.ctx.org_id)
            .bind(outbound)
            .bind(sms)
            .bind(state)
            .bind(error)
            .execute(&fx.db.pool)
            .await
            .unwrap();
        }
        let mut conn = fx.db.pool.acquire().await.unwrap();
        let response = conversation(&fx.ctx, &mut conn, client).await.unwrap();
        let [
            MessageSchema::Inbound(inbound),
            MessageSchema::Outbound(outbound),
        ] = &response.messages[..]
        else {
            panic!("ожидались входящее и исходящее: {response:?}");
        };
        assert_eq!(
            (inbound.body.as_str(), inbound.received_via),
            ("Привет", sms)
        );
        assert_eq!(inbound.created_at, "2026-12-07T09:58:00Z");
        assert_eq!(outbound.author_employee_id, Some(fx.ctx.employee.id));
        let mut states: Vec<_> = outbound
            .deliveries
            .iter()
            .map(|it| (it.state, it.error_message.clone()))
            .collect();
        states.sort_by_key(|it| it.1.clone());
        assert_eq!(
            states,
            [
                (DeliveryStateSchema::Pending, None),
                (DeliveryStateSchema::Failed, Some(String::new())),
                (DeliveryStateSchema::Failed, Some("нет связи".into())),
            ]
        );
        let other = fx.db.ctx().await.unwrap();
        let foreign = conversation(&other, &mut conn, client).await.unwrap();
        assert!(foreign.messages.is_empty());
    }

    #[tokio::test]
    async fn sms_offers_phones_and_telegram_needs_binding() {
        let fx = Fixture::new().await;
        let client = fx.client(fx.ctx.org_id, "Клиент").await;
        let sms = fx.integration(fx.ctx.org_id, "SMS", SMS, true).await;
        let bot = fx.integration(fx.ctx.org_id, "Бот", BOT, true).await;
        fx.integration(fx.ctx.org_id, "Выключенный", SMS, false)
            .await;
        let other = fx.db.ctx().await.unwrap();
        fx.integration(other.org_id, "Чужой", SMS, true).await;

        let channels = fx.channels(client).await;
        assert_eq!(
            channels
                .iter()
                .map(|it| (it.name.as_str(), it.available))
                .collect::<Vec<_>>(),
            [("SMS", false), ("Бот", false)]
        );

        fx.contact(
            client,
            ContactType::Phone,
            "+79990001122",
            Some("папа"),
            true,
        )
        .await;
        fx.contact(client, ContactType::Telegram, "@client", None, false)
            .await;
        fx.contact(
            client,
            ContactType::Phone,
            "+79990003344",
            Some("мама"),
            false,
        )
        .await;
        let channels = fx.channels(client).await;
        assert_eq!(channels[0].id, sms);
        assert_eq!(channels[0].provider, ChannelProviderSchema::SmscSms);
        assert!(channels[0].available);
        assert_eq!(
            channels[0]
                .contacts
                .iter()
                .map(|it| (it.value.as_str(), it.label.as_deref(), it.is_primary))
                .collect::<Vec<_>>(),
            [
                ("+79990001122", Some("папа"), true),
                ("+79990003344", Some("мама"), false)
            ]
        );
        assert_eq!(channels[1].provider, ChannelProviderSchema::TelegramBot);
        assert!(!channels[1].available);
        assert!(channels[1].contacts.is_empty());

        fx.binding(bot, client, "chat-1").await;
        let channels = fx.channels(client).await;
        assert!(channels[1].available);
        assert!(channels[1].contacts.is_empty());
    }

    #[tokio::test]
    async fn inbox_mixes_conversations_and_chats_newest_first() {
        let fx = Fixture::new().await;
        let bot = fx.integration(fx.ctx.org_id, "Бот клуба", BOT, true).await;
        let ivanov = fx.client(fx.ctx.org_id, "Иванов").await;
        let petrov = fx.client(fx.ctx.org_id, "Петров").await;
        let silent = fx.client(fx.ctx.org_id, "Молчун").await;
        fx.conversation(silent).await;
        fx.message(ivanov, "INBOUND", "Первое", minutes_ago(5), Some(bot))
            .await;
        fx.message(ivanov, "INBOUND", "Второе", minutes_ago(4), Some(bot))
            .await;
        fx.message(ivanov, "OUTBOUND", "Ждём вас в среду", minutes_ago(3), None)
            .await;
        fx.message(petrov, "OUTBOUND", "Ждём вас", minutes_ago(10), None)
            .await;
        sqlx::query(
            "INSERT INTO channel_chats (id, integration_id, org_id, address, display_name, username, phone)
             VALUES (gen_random_uuid(), $1, $2, '100', 'Пётр', 'petr', '+79001234567')",
        )
        .bind(bot)
        .bind(fx.ctx.org_id)
        .execute(&fx.db.pool)
        .await
        .unwrap();
        fx.receipt(fx.ctx.org_id, bot, "100", "первое", minutes_ago(2))
            .await;
        fx.receipt(fx.ctx.org_id, bot, "100", "второе", minutes_ago(1))
            .await;
        let other = fx.db.ctx().await.unwrap();
        let foreign = fx.integration(other.org_id, "Чужой", SMS, true).await;
        fx.receipt(other.org_id, foreign, "100", "чужое", minutes_ago(0))
            .await;

        let page = fx.inbox(InboxFilterSchema::All, 50, 0).await;
        assert_eq!(page.total, 3);
        assert_eq!(
            page.items.iter().map(label).collect::<Vec<_>>(),
            ["chat:100", "Иванов", "Петров"]
        );
        let InboxItemSchema::Unresolved(chat) = &page.items[0] else {
            panic!()
        };
        assert_eq!(
            (
                chat.unresolved_count,
                chat.last_message_body.as_str(),
                chat.channel_name.as_str()
            ),
            (2, "второе", "Бот клуба")
        );
        assert_eq!(
            (
                chat.display_name.as_str(),
                chat.username.as_deref(),
                chat.phone.as_deref()
            ),
            ("Пётр", Some("petr"), Some("+79001234567"))
        );
        assert_eq!(chat.last_message_at, "2026-12-07T09:59:00Z");
        let InboxItemSchema::Client(client) = &page.items[1] else {
            panic!()
        };
        assert_eq!(client.client_id, ivanov);
        assert_eq!(client.last_message_body, "Ждём вас в среду");
        assert_eq!(
            client.last_message_direction,
            InboxMessageDirectionSchema::Outbound
        );
        assert_eq!(client.unread_count, 2);

        let page = fx.inbox(InboxFilterSchema::All, 1, 1).await;
        assert_eq!(
            (page.total, page.items.iter().map(label).collect::<Vec<_>>()),
            (3, vec!["Иванов".to_owned()])
        );
    }

    #[tokio::test]
    async fn inbox_filters_and_counter() {
        let fx = Fixture::new().await;
        let bot = fx.integration(fx.ctx.org_id, "Бот", BOT, true).await;
        let ivanov = fx.client(fx.ctx.org_id, "Иванов").await;
        let petrov = fx.client(fx.ctx.org_id, "Петров").await;
        assert_eq!(fx.inbox(InboxFilterSchema::All, 50, 0).await.items, []);
        assert_eq!(fx.counter().await, 0);

        fx.message(
            ivanov,
            "INBOUND",
            "Непрочитанное",
            minutes_ago(1),
            Some(bot),
        )
        .await;
        fx.message(petrov, "INBOUND", "Прочитанное", minutes_ago(2), Some(bot))
            .await;
        fx.read_up_to(petrov, minutes_ago(2)).await;
        fx.receipt(fx.ctx.org_id, bot, "100", "Кто это?", minutes_ago(0))
            .await;

        assert_eq!(
            fx.labels(InboxFilterSchema::Unread).await,
            ["chat:100", "Иванов"]
        );
        assert_eq!(fx.labels(InboxFilterSchema::Unresolved).await, ["chat:100"]);
        assert_eq!(fx.counter().await, 2);
        fx.read_up_to(ivanov, minutes_ago(0)).await;
        sqlx::query("UPDATE inbound_receipts SET state = 'RESOLVED'")
            .execute(&fx.db.pool)
            .await
            .unwrap();
        assert_eq!(fx.counter().await, 0);
    }

    #[tokio::test]
    async fn triage_chat_lists_unresolved_in_receive_order() {
        let fx = Fixture::new().await;
        let bot = fx.integration(fx.ctx.org_id, "Бот", BOT, true).await;
        fx.receipt(fx.ctx.org_id, bot, "100", "второе", minutes_ago(1))
            .await;
        fx.receipt(fx.ctx.org_id, bot, "100", "первое", minutes_ago(2))
            .await;
        fx.receipt(fx.ctx.org_id, bot, "200", "другой чат", minutes_ago(3))
            .await;
        let mut conn = fx.db.pool.acquire().await.unwrap();
        let messages = triage_chat(&fx.ctx, &mut conn, bot, "100")
            .await
            .unwrap()
            .messages;
        assert_eq!(
            messages
                .iter()
                .map(|it| it.body.as_str())
                .collect::<Vec<_>>(),
            ["первое", "второе"]
        );
        assert_eq!(messages[0].received_at, "2026-12-07T09:58:00Z");
        let other = fx.db.ctx().await.unwrap();
        assert!(
            triage_chat(&other, &mut conn, bot, "100")
                .await
                .unwrap()
                .messages
                .is_empty()
        );
    }
}
