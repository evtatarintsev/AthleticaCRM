//! Коды входа в кабинет через Telegram Gateway платформы — `TelegramGatewayApi`, `ProviderTelegramGateway` и
//! `TelegramVerificationCodeSender`. Токен аккаунта — `TELEGRAM_GATEWAY_TOKEN`, адрес — `TELEGRAM_GATEWAY_API_URL`
//! (на стенде e2e — заглушка), прокси — общие с Bot API `TELEGRAM_PROXIES`. Код и токен в журнал не пишутся.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use athletica_core::values::kotlin_trim;
use domain::client_contacts::PhoneDigits;
use domain::clientapp::codes::{
    CODE_TTL, CodeDeliveryError, ProviderFuture, VerificationCode, VerificationCodeSender,
    phone_tail,
};
use serde_json::{Value, json};

use crate::telegram::{TelegramProxy, proxy_clients};

/// Предел ожидания ответа одного клиента.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// Ошибка Gateway о недействительном токене: отказ, а не «номер без Telegram».
const ACCESS_TOKEN_INVALID: &str = "ACCESS_TOKEN_INVALID";
/// Причина отказа, когда Gateway не ответил.
const UNAVAILABLE: &str = "UNAVAILABLE";
/// Причина отказа, когда токен платформы не задан.
const NOT_CONFIGURED: &str = "NOT_CONFIGURED";

/// Ответ Gateway API — `GatewayResult`; остаток баланса (`remaining_balance`) не нужен и не читается.
#[derive(Debug, Clone, PartialEq, Eq)]
enum GatewayResult {
    /// `ok = true` с идентификатором запроса Gateway.
    Ok(String),
    /// `ok = false` со строкой ошибки Gateway; без неё — `HTTP <статус>`.
    Error(String),
    /// Ответа API нет: сеть, таймаут или не-JSON ответ.
    Unavailable,
}

/// Отправитель кода входа через Telegram Gateway: клиенты по прокси перебираются только при ошибке соединения —
/// после таймаута запрос мог дойти, и повтор оплатил бы проверку или отправил код дважды.
pub struct TelegramGatewaySender {
    /// Клиенты по прокси.
    clients: Vec<reqwest::Client>,
    /// Индекс последнего удачного клиента.
    current: AtomicUsize,
    /// Адрес API без `/` в конце.
    base_url: String,
    /// Токен аккаунта платформы; пусто — отправка отказывает `NOT_CONFIGURED` без запроса.
    token: String,
}

impl TelegramGatewaySender {
    /// Отправитель через прокси [proxies] к Gateway API по адресу [base_url] с токеном [token].
    pub fn new(proxies: &[TelegramProxy], base_url: &str, token: &str) -> anyhow::Result<Self> {
        Ok(Self {
            clients: proxy_clients(proxies, REQUEST_TIMEOUT)?,
            current: AtomicUsize::new(0),
            base_url: base_url.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        })
    }

    /// Отправка кода [code] на [phone] — `ProviderTelegramGateway.send`: сначала `checkSendAbility` (платная, только
    /// если доставить можно), затем бесплатная `sendVerificationMessage` с её `request_id`.
    async fn deliver(
        &self,
        phone: &PhoneDigits,
        code: &VerificationCode,
    ) -> Result<(), CodeDeliveryError> {
        if kotlin_trim(&self.token).is_empty() {
            return Err(failed(phone, NOT_CONFIGURED));
        }
        let e164 = format!("+{}", phone.as_str());
        let request_id = match self
            .call("checkSendAbility", &json!({"phone_number": e164}))
            .await
        {
            GatewayResult::Ok(request_id) => request_id,
            GatewayResult::Error(error) if error == ACCESS_TOKEN_INVALID => {
                return Err(failed(phone, &error));
            }
            GatewayResult::Error(error) => {
                tracing::info!(
                    "Telegram Gateway: на номер *{} доставить нельзя ({error})",
                    phone_tail(phone)
                );
                return Err(CodeDeliveryError::Undeliverable);
            }
            GatewayResult::Unavailable => return Err(failed(phone, UNAVAILABLE)),
        };
        let body = json!({
            "phone_number": e164,
            "request_id": request_id,
            "code": code.as_str(),
            "ttl": CODE_TTL.as_secs(),
        });
        match self.call("sendVerificationMessage", &body).await {
            GatewayResult::Ok(_) => Ok(()),
            GatewayResult::Error(error) => Err(failed(phone, &error)),
            GatewayResult::Unavailable => Err(failed(phone, UNAVAILABLE)),
        }
    }

    /// Вызывает метод [method] с телом [body], перебирая клиенты при ошибках соединения.
    async fn call(&self, method: &str, body: &Value) -> GatewayResult {
        let start = self.current.load(Ordering::Relaxed);
        for attempt in 0..self.clients.len() {
            let index = (start + attempt) % self.clients.len();
            let response = self.clients[index]
                .post(format!("{}/{method}", self.base_url))
                .bearer_auth(&self.token)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body.to_string())
                .send()
                .await;
            let answer = match response {
                Ok(response) => {
                    let status = response.status().as_u16();
                    response.text().await.map(|text| (status, text))
                }
                Err(err) => Err(err),
            };
            match answer {
                Ok((status, text)) => {
                    self.current.store(index, Ordering::Relaxed);
                    return parse(status, &text);
                }
                Err(err) if err.is_timeout() && !err.is_connect() => {
                    tracing::warn!(
                        "Telegram Gateway {method}: клиент #{index} не дождался ответа, повтора нет"
                    );
                    return GatewayResult::Unavailable;
                }
                Err(err) => {
                    tracing::warn!(
                        "Telegram Gateway {method}: клиент #{index} недоступен ({})",
                        err.without_url()
                    );
                }
            }
        }
        tracing::warn!("Telegram Gateway {method}: ни один прокси не ответил");
        GatewayResult::Unavailable
    }
}

impl VerificationCodeSender for TelegramGatewaySender {
    fn send<'a>(
        &'a self,
        phone: &'a PhoneDigits,
        code: &'a VerificationCode,
    ) -> ProviderFuture<'a, Result<(), CodeDeliveryError>> {
        Box::pin(self.deliver(phone, code))
    }
}

/// Отказ с причиной [reason]; пишет её в журнал с концом номера [phone].
fn failed(phone: &PhoneDigits, reason: &str) -> CodeDeliveryError {
    tracing::error!(
        "Telegram Gateway: код на *{} не отправлен ({reason})",
        phone_tail(phone)
    );
    CodeDeliveryError::Failed(reason.to_owned())
}

/// Ответ со статусом [status] и телом [text]: не JSON-объект — [`GatewayResult::Unavailable`].
fn parse(status: u16, text: &str) -> GatewayResult {
    let Ok(Value::Object(envelope)) = serde_json::from_str::<Value>(text) else {
        tracing::warn!("Telegram Gateway: ответ HTTP {status} не в формате API");
        return GatewayResult::Unavailable;
    };
    let ok = envelope.get("ok").and_then(content).as_deref() == Some("true");
    let request_id = envelope
        .get("result")
        .and_then(Value::as_object)
        .and_then(|result| result.get("request_id"))
        .and_then(content);
    match request_id {
        Some(request_id) if ok => GatewayResult::Ok(request_id),
        _ => GatewayResult::Error(
            envelope
                .get("error")
                .and_then(content)
                .unwrap_or_else(|| format!("HTTP {status}")),
        ),
    }
}

/// Строковое значение примитива JSON (число и логическое — тоже строкой); `null`, объект и массив — `None`, как
/// `jsonPrimitive.contentOrNull`.
pub(crate) fn content(value: &Value) -> Option<String> {
    match value {
        Value::String(it) => Some(it.clone()),
        Value::Number(it) => Some(it.to_string()),
        Value::Bool(it) => Some(it.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// Отправитель режима разработки — `LoggingVerificationCodeSender`: пишет код в журнал вместо Telegram. Только
/// в отладочной сборке, как в Kotlin только при `developmentMode`.
#[cfg(debug_assertions)]
pub struct LoggingCodeSender;

#[cfg(debug_assertions)]
impl VerificationCodeSender for LoggingCodeSender {
    fn send<'a>(
        &'a self,
        phone: &'a PhoneDigits,
        code: &'a VerificationCode,
    ) -> ProviderFuture<'a, Result<(), CodeDeliveryError>> {
        Box::pin(async move {
            tracing::info!(
                "Код входа в кабинет для {}: {}",
                phone.as_str(),
                code.as_str()
            );
            Ok(())
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::Request;
    use axum::routing::any;

    use super::*;
    use crate::telegram::TelegramProxyType;
    use crate::telegram::tests::closed_address;

    /// Записанный запрос к заглушке: путь, `Authorization` и тело.
    type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

    /// Заглушка Gateway: ответ по пути из [answer]; запросы — в возвращаемом списке.
    async fn gateway(answer: fn(&str) -> (u16, &'static str)) -> (String, Seen) {
        let seen: Seen = Arc::default();
        let app = Router::new().fallback(any({
            let seen = seen.clone();
            move |request: Request| async move {
                let path = request.uri().path().to_owned();
                let auth = request
                    .headers()
                    .get("authorization")
                    .map(|it| it.to_str().unwrap().to_owned())
                    .unwrap_or_default();
                let bytes = axum::body::to_bytes(request.into_body(), usize::MAX)
                    .await
                    .unwrap();
                seen.lock().unwrap().push((
                    path.clone(),
                    auth,
                    serde_json::from_slice(&bytes).unwrap(),
                ));
                let (status, body) = answer(&path);
                (axum::http::StatusCode::from_u16(status).unwrap(), body)
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}"), seen)
    }

    fn phone() -> PhoneDigits {
        PhoneDigits::from("+7 903 123-45-67").unwrap()
    }

    fn code() -> VerificationCode {
        VerificationCode::parse("123456").unwrap()
    }

    #[tokio::test]
    async fn checks_ability_then_sends_code_with_request_id() {
        let (url, seen) = gateway(|path| match path {
            "/checkSendAbility" => (
                200,
                r#"{"ok":true,"result":{"request_id":"r1","remaining_balance":"9.5"}}"#,
            ),
            _ => (200, r#"{"ok":true,"result":{"request_id":"r1"}}"#),
        })
        .await;
        let sender = TelegramGatewaySender::new(&[], &format!("{url}/"), "token").unwrap();

        assert_eq!(sender.send(&phone(), &code()).await, Ok(()));

        let seen = seen.lock().unwrap();
        assert_eq!(
            *seen,
            vec![
                (
                    "/checkSendAbility".to_owned(),
                    "Bearer token".to_owned(),
                    json!({"phone_number": "+79031234567"})
                ),
                (
                    "/sendVerificationMessage".to_owned(),
                    "Bearer token".to_owned(),
                    json!({"phone_number": "+79031234567", "request_id": "r1", "code": "123456", "ttl": 300})
                ),
            ]
        );
    }

    #[tokio::test]
    async fn number_without_telegram_is_undeliverable_and_bad_token_is_failure() {
        let (url, seen) =
            gateway(|_| (400, r#"{"ok":false,"error":"PHONE_NUMBER_INVALID"}"#)).await;
        let sender = TelegramGatewaySender::new(&[], &url, "token").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Undeliverable)
        );
        assert_eq!(seen.lock().unwrap().len(), 1);

        let (url, _) = gateway(|_| (401, r#"{"ok":false,"error":"ACCESS_TOKEN_INVALID"}"#)).await;
        let sender = TelegramGatewaySender::new(&[], &url, "token").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Failed("ACCESS_TOKEN_INVALID".into()))
        );
    }

    #[tokio::test]
    async fn send_error_html_answer_and_missing_token_are_failures() {
        let (url, _) = gateway(|path| match path {
            "/checkSendAbility" => (200, r#"{"ok":true,"result":{"request_id":"r1"}}"#),
            _ => (200, r#"{"ok":false}"#),
        })
        .await;
        let sender = TelegramGatewaySender::new(&[], &url, "token").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Failed("HTTP 200".into()))
        );

        let (url, _) = gateway(|_| (502, "<html>")).await;
        let sender = TelegramGatewaySender::new(&[], &url, "token").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Failed(UNAVAILABLE.into()))
        );

        let (url, seen) = gateway(|_| (200, "{}")).await;
        let sender = TelegramGatewaySender::new(&[], &url, " ").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Failed(NOT_CONFIGURED.into()))
        );
        assert!(seen.lock().unwrap().is_empty());
    }

    /// Недоступный прокси пропускается, следующий становится основным; недоступны все — `UNAVAILABLE`.
    #[tokio::test]
    async fn dead_proxy_rotates_to_next() {
        let (url, seen) = gateway(|_| (200, r#"{"ok":true,"result":{"request_id":"r1"}}"#)).await;
        let proxy = |url: &str| -> TelegramProxy {
            let (host, port) = url.trim_start_matches("http://").rsplit_once(':').unwrap();
            TelegramProxy {
                kind: TelegramProxyType::Http,
                host: host.into(),
                port: port.parse().unwrap(),
                credentials: None,
            }
        };
        let dead = proxy(&closed_address().await);
        let sender = TelegramGatewaySender::new(
            &[dead.clone(), proxy(&url)],
            "http://gateway.test",
            "token",
        )
        .unwrap();
        assert_eq!(sender.send(&phone(), &code()).await, Ok(()));
        assert_eq!(sender.current.load(Ordering::Relaxed), 1);
        assert_eq!(seen.lock().unwrap().len(), 2);

        let sender = TelegramGatewaySender::new(&[dead], "http://gateway.test", "token").unwrap();
        assert_eq!(
            sender.send(&phone(), &code()).await,
            Err(CodeDeliveryError::Failed(UNAVAILABLE.into()))
        );
    }
}
