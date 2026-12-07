//! Исходящие доставки — outbox сообщений, запросная часть `DbDeliveries` (`create`).
//!
//! Доставка — строка `message_deliveries` в состоянии `PENDING` с разрешённым адресом получателя; её забирает,
//! отправляет провайдеру и переводит в `SENT`/`FAILED` Kotlin-воркер `MessageDispatcher` (текст — из
//! `messages.body`). Формат строки сверяют эталон `testdata/messaging/outbound.json`, тест
//! `messaging::tests::send_writes_outbox_rows_like_kotlin` и Kotlin `RustOutboxRowsTest`. Воркерная часть
//! (`pending`, `claim`, переходы) — задача 14.1.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, DeliveryId, MessageId};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::channels::channel_not_found;

/// Включённая интеграция канала, проверенная в текущей транзакции: только в неё можно поставить доставку.
/// Строка интеграции держится `FOR SHARE` до конца транзакции.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnabledChannel(ChannelIntegrationId);

/// Интеграция [id] организации [ctx], если она включена: нет или чужая — `CHANNEL_NOT_FOUND`, выключена —
/// `CHANNEL_DISABLED`. Проверяется до разрешения адреса получателя, как в `DbDeliveries.create`.
pub async fn enabled_channel(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ChannelIntegrationId,
) -> Result<EnabledChannel, AppError> {
    let enabled: Option<bool> = sqlx::query_scalar(
        "SELECT enabled FROM channel_integrations WHERE id = $1 AND org_id = $2 FOR SHARE",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    athletica_core::ensure!(
        enabled.ok_or_else(channel_not_found)?,
        "CHANNEL_DISABLED",
        "Канал отключён"
    );
    Ok(EnabledChannel(id))
}

/// Ставит доставку сообщения [message_id] в канал [channel] на адрес [recipient_address] в состоянии `PENDING`
/// с нулём попыток, момент постановки — [now].
pub async fn create(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    message_id: MessageId,
    channel: EnabledChannel,
    recipient_address: &str,
    now: Timestamp,
) -> Result<DeliveryId, AppError> {
    let id = DeliveryId::generate();
    sqlx::query(
        "INSERT INTO message_deliveries (
             id, org_id, message_id, channel_integration_id, recipient_address, state, attempts, created_at
         )
         VALUES ($1, $2, $3, $4, $5, 'PENDING', 0, $6)",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(message_id)
    .bind(channel.0)
    .bind(recipient_address)
    .bind(now.to_sqlx())
    .execute(tx)
    .await?;
    Ok(id)
}
