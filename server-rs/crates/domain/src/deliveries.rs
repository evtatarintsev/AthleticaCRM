//! Исходящие доставки — outbox сообщений, аналог `DbDeliveries` и `PendingDelivery`.
//!
//! Доставка — строка `message_deliveries` в состоянии `PENDING` с разрешённым адресом получателя. Запрос её только
//! ставит ([`create`]); воркер (`server::workers::messages`, аналог `MessageDispatcher`) выбирает ([`pending`]),
//! захватывает ([`claim`]), отправляет провайдеру текст из `messages.body` и исполняет переход
//! ([`PendingDelivery::next`], [`settle`]). Worker-путь кросс-организационный. Формат строки сверяют эталон
//! `testdata/messaging/outbound.json`, тест `messaging::tests::send_writes_outbox_rows_like_kotlin` и Kotlin
//! `RustOutboxRowsTest`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ChannelIntegrationId, DeliveryId, MessageId};
use athletica_core::messaging::ChannelConfig;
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

/// Ошибка отправки: код и описание — провайдера или домена.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryError {
    /// Машиночитаемый код.
    pub code: String,
    /// Описание.
    pub message: String,
}

impl DeliveryError {
    /// Ошибка с кодом [code] и описанием [message].
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Исход попытки отправки провайдеру — `SendResult`: временный сбой можно повторить, окончательный — нет.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendResult {
    /// Отправлено; идентификатор сообщения у провайдера.
    Sent(String),
    /// Временная ошибка (недоступность, таймаут, rate-limit) — повтор имеет смысл.
    Transient(DeliveryError),
    /// Окончательный отказ (адрес негоден, бот заблокирован) — повтор бессмысленен.
    Permanent(DeliveryError),
}

/// Переход доставки из `PENDING`, выбранный [`PendingDelivery::next`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryTransition {
    /// В `SENT` с идентификатором у провайдера.
    MarkSent(String),
    /// Остаться в `PENDING`, увеличив счётчик попыток и запомнив ошибку.
    Retry(DeliveryError),
    /// В терминальный `FAILED`.
    Fail(DeliveryError),
}

/// Захваченная доставка, ожидающая отправки: настройки канала, адрес и текст сообщения.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingDelivery {
    /// Идентификатор доставки.
    pub id: DeliveryId,
    /// Настройки канала, через который идёт доставка.
    pub config: ChannelConfig,
    /// Адрес получателя в адресном пространстве канала.
    pub recipient_address: String,
    /// Текст сообщения.
    pub body: String,
    /// Сделанные попытки.
    pub attempts: i32,
}

impl PendingDelivery {
    /// Переход по результату [result]: успех — `SENT`, окончательная ошибка — `FAILED`, временная — повтор, пока
    /// попытка не [max_retries]-я по счёту, после неё — `FAILED`.
    pub fn next(&self, result: SendResult, max_retries: i32) -> DeliveryTransition {
        match result {
            SendResult::Sent(reference) => DeliveryTransition::MarkSent(reference),
            SendResult::Permanent(error) => DeliveryTransition::Fail(error),
            SendResult::Transient(error) if self.attempts + 1 >= max_retries => {
                DeliveryTransition::Fail(error)
            }
            SendResult::Transient(error) => DeliveryTransition::Retry(error),
        }
    }
}

/// Идентификаторы до [limit] доставок в `PENDING` по включённым интеграциям, старые первыми; выключенные остаются
/// ждать. Снимок без блокировок: перед отправкой доставку захватывает [`claim`].
pub async fn pending(tx: &mut PgConnection, limit: i64) -> Result<Vec<DeliveryId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT d.id
         FROM message_deliveries d
         JOIN channel_integrations c ON c.id = d.channel_integration_id
         WHERE d.state = 'PENDING' AND c.enabled = true
         ORDER BY d.created_at
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(tx)
    .await?)
}

/// Захватывает доставку [id] до конца транзакции (`FOR UPDATE SKIP LOCKED`), если она всё ещё `PENDING` и её
/// интеграция включена; `None` — уже обработана или её держит другой обработчик. Настройки канала читаются тем же
/// запросом (`senderById` Kotlin): интеграцию с доставками удалить нельзя (внешний ключ).
pub async fn claim(
    tx: &mut PgConnection,
    id: DeliveryId,
) -> Result<Option<PendingDelivery>, AppError> {
    let row: Option<(String, String, String, i32)> = sqlx::query_as(
        "SELECT c.config::text, d.recipient_address, m.body, d.attempts
         FROM message_deliveries d
         JOIN messages m ON m.id = d.message_id
         JOIN channel_integrations c ON c.id = d.channel_integration_id
         WHERE d.id = $1 AND d.state = 'PENDING' AND c.enabled = true
         FOR UPDATE OF d SKIP LOCKED",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    row.map(|(config, recipient_address, body, attempts)| {
        Ok(PendingDelivery {
            id,
            config: ChannelConfig::from_json(&config)?,
            recipient_address,
            body,
            attempts,
        })
    })
    .transpose()
}

/// Исполняет переход [transition] доставки [id] в момент [now]; доставка уже не `PENDING` —
/// `DELIVERY_NOT_PENDING`.
pub async fn settle(
    tx: &mut PgConnection,
    id: DeliveryId,
    transition: &DeliveryTransition,
    now: Timestamp,
) -> Result<(), AppError> {
    let query = match transition {
        DeliveryTransition::MarkSent(reference) => sqlx::query(
            "UPDATE message_deliveries
             SET state = 'SENT', provider_message_ref = $2, sent_at = $3, error_code = NULL, error_message = NULL
             WHERE id = $1 AND state = 'PENDING'",
        )
        .bind(id)
        .bind(reference)
        .bind(now.to_sqlx()),
        DeliveryTransition::Retry(error) => sqlx::query(
            "UPDATE message_deliveries
             SET attempts = attempts + 1, error_code = $2, error_message = $3
             WHERE id = $1 AND state = 'PENDING'",
        )
        .bind(id)
        .bind(&error.code)
        .bind(&error.message),
        DeliveryTransition::Fail(error) => sqlx::query(
            "UPDATE message_deliveries
             SET state = 'FAILED', error_code = $2, error_message = $3
             WHERE id = $1 AND state = 'PENDING'",
        )
        .bind(id)
        .bind(&error.code)
        .bind(&error.message),
    };
    let updated = query.execute(tx).await?.rows_affected();
    athletica_core::ensure!(
        updated == 1,
        "DELIVERY_NOT_PENDING",
        "Доставка уже не ожидает отправки"
    );
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use super::*;

    fn delivery(attempts: i32) -> PendingDelivery {
        PendingDelivery {
            id: DeliveryId::generate(),
            config: ChannelConfig::SmscSms {
                login: "l".into(),
                password: "p".into(),
            },
            recipient_address: "+7".into(),
            body: "Привет".into(),
            attempts,
        }
    }

    #[test]
    fn transient_failure_retries_until_last_attempt() {
        let error = DeliveryError::new("TIMEOUT", "таймаут");
        assert_eq!(
            delivery(0).next(SendResult::Transient(error.clone()), 5),
            DeliveryTransition::Retry(error.clone())
        );
        assert_eq!(
            delivery(4).next(SendResult::Transient(error.clone()), 5),
            DeliveryTransition::Fail(error.clone())
        );
        assert_eq!(
            delivery(0).next(SendResult::Permanent(error.clone()), 5),
            DeliveryTransition::Fail(error)
        );
        assert_eq!(
            delivery(0).next(SendResult::Sent("ref".into()), 5),
            DeliveryTransition::MarkSent("ref".into())
        );
    }
}
