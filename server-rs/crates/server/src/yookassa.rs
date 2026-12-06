//! Адаптер платёжного шлюза ЮKassa — аналог `infra/yookassa` (`YookassaApi`, `YookassaPaymentGateway`):
//! HTTP-клиент `reqwest` за трейтом [`PaymentGateway`]. Адрес API — `YOOKASSA_API_URL`, на стенде e2e —
//! заглушка WireMock. Сбой сети, ошибка API и негодный ответ — [`AppError::Internal`] (HTTP 500), как
//! `PaymentGatewayError`; подробность — только в лог.

use std::str::FromStr;
use std::time::Duration;

use athletica_core::errors::AppError;
use athletica_core::money::{Currency, Money};
use domain::payments::{
    GatewayFuture, GatewayPayment, PaymentCreateRequest, PaymentCreateResult, PaymentGateway,
};
use reqwest::{RequestBuilder, Response, StatusCode, header};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::config::YookassaConfig;

/// Шлюз ЮKassa: одностадийные платежи с подтверждением переходом на форму оплаты.
pub struct YookassaGateway {
    /// Клиент HTTP с таймаутами `createYookassaHttpClient`: запрос 10 с, соединение 5 с.
    http: reqwest::Client,
    /// Настройки магазина и адрес API.
    config: YookassaConfig,
}

/// Сумма в API ЮKassa: строка с десятичной точкой и код валюты.
#[derive(Deserialize)]
struct YookassaAmount {
    /// Сумма в основных единицах, например `1200.50`.
    value: String,
    /// Код валюты.
    currency: String,
}

/// Платёж в ответе API ЮKassa; неизвестные поля пропускаются.
#[derive(Deserialize)]
struct YookassaPayment {
    /// Идентификатор платежа у ЮKassa.
    id: String,
    /// Статус: `pending`, `succeeded`, `canceled`…
    status: String,
    /// Сумма платежа.
    amount: YookassaAmount,
    /// Подтверждение; у созданного платежа — адрес формы оплаты.
    #[serde(default)]
    confirmation: Option<YookassaConfirmation>,
}

/// Поле `confirmation` ответа.
#[derive(Deserialize)]
struct YookassaConfirmation {
    /// Адрес формы оплаты.
    #[serde(default)]
    confirmation_url: Option<String>,
}

/// Тело ответа API с ошибкой.
#[derive(Deserialize, Default)]
struct YookassaError {
    /// Машиночитаемый код ошибки.
    code: Option<String>,
    /// Описание ошибки.
    description: Option<String>,
    /// Параметр запроса, к которому относится ошибка.
    parameter: Option<String>,
}

impl YookassaGateway {
    /// Шлюз по настройкам [config]; запросов при создании не делает.
    pub fn new(config: &YookassaConfig) -> anyhow::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .connect_timeout(Duration::from_secs(5))
                .build()?,
            config: config.clone(),
        })
    }

    /// Запрос [request] с Basic-аутентификацией магазина.
    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        request.basic_auth(&self.config.shop_id, Some(&self.config.secret_key))
    }

    /// Адрес платежа [id] (`GET /payments/{id}`): идентификатор приходит из уведомления, поэтому кодируется
    /// как один сегмент пути, включая `/`.
    fn payment_url(&self, id: &str) -> Result<reqwest::Url, AppError> {
        let mut url = reqwest::Url::parse(&self.config.api_url)
            .map_err(|err| internal(format!("YOOKASSA_API_URL — не адрес: {err}")))?;
        url.path_segments_mut()
            .map_err(|()| internal("YOOKASSA_API_URL не может иметь путь"))?
            .pop_if_empty()
            .extend(["payments", id]);
        Ok(url)
    }

    /// Создаёт платёж (`YookassaApi.createPayment`).
    async fn create(
        &self,
        request: &PaymentCreateRequest,
    ) -> Result<PaymentCreateResult, AppError> {
        let body = json!({
            "amount": {
                "value": request.amount.to_db().to_string(),
                "currency": request.amount.currency.code(),
            },
            "confirmation": { "type": "redirect", "return_url": self.config.return_url },
            "description": request.description,
            "capture": true,
        });
        let response = self
            .authorized(self.http.post(format!("{}/payments", self.config.api_url)))
            .header("Idempotence-Key", &request.idempotency_key)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(unavailable)?;
        let payment: YookassaPayment = parse(ensure_success(response).await?).await?;
        let confirmation_url = payment
            .confirmation
            .and_then(|it| it.confirmation_url)
            .ok_or_else(|| {
                internal(format!(
                    "ЮKassa не вернула confirmation_url для платежа {}",
                    payment.id
                ))
            })?;
        Ok(PaymentCreateResult {
            external_payment_id: payment.id,
            confirmation_url,
        })
    }

    /// Платёж по данным ЮKassa (`YookassaApi.payment`): 404 — `None`. Идентификатор `.` или `..` — `None` без
    /// запроса: крейт `url` такой сегмент отбрасывает, и запрос ушёл бы к списку платежей, а не к платежу.
    async fn find(&self, id: &str) -> Result<Option<GatewayPayment>, AppError> {
        if matches!(id, "." | "..") {
            return Ok(None);
        }
        let response = self
            .authorized(self.http.get(self.payment_url(id)?))
            .send()
            .await
            .map_err(unavailable)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let payment: YookassaPayment = parse(ensure_success(response).await?).await?;
        let currency = Currency::from_code(&payment.amount.currency)?;
        Ok(Some(GatewayPayment {
            succeeded: payment.status == "succeeded",
            amount: Money::new(minor_units(&payment.amount.value, currency)?, currency),
        }))
    }
}

impl PaymentGateway for YookassaGateway {
    fn create_payment<'a>(
        &'a self,
        request: &'a PaymentCreateRequest,
    ) -> GatewayFuture<'a, PaymentCreateResult> {
        Box::pin(self.create(request))
    }

    fn payment<'a>(
        &'a self,
        external_payment_id: &'a str,
    ) -> GatewayFuture<'a, Option<GatewayPayment>> {
        Box::pin(self.find(external_payment_id))
    }
}

/// Сумма [value] в основных единицах в минорных единицах [currency]: дробь мельче минорной единицы или
/// значение вне `i64` — сбой, как `movePointRight(...).longValueExact()`.
fn minor_units(value: &str, currency: Currency) -> Result<i64, AppError> {
    let bad = || internal(format!("Некорректная сумма ЮKassa: {value}"));
    let scaled = Decimal::from_str(value)
        .ok()
        .and_then(|it| it.checked_mul(Decimal::from(10_i64.pow(currency.fraction_digits()))))
        .ok_or_else(bad)?;
    if !scaled.fract().is_zero() {
        return Err(bad());
    }
    i64::try_from(scaled).map_err(|_| bad())
}

/// Ответ [response] при успешном статусе; иначе — сбой шлюза с описанием из тела ошибки ЮKassa
/// (`throwYookassaError`).
async fn ensure_success(response: Response) -> Result<Response, AppError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let error: YookassaError = response
        .bytes()
        .await
        .ok()
        .and_then(|body| serde_json::from_slice(&body).ok())
        .unwrap_or_default();
    let mut detail = String::new();
    if let Some(description) = error.description {
        detail.push_str(&description);
    }
    if let Some(parameter) = error.parameter {
        detail.push_str(&format!(" (параметр: {parameter})"));
    }
    if let Some(code) = error.code {
        detail.push_str(&format!(" [{code}]"));
    }
    if detail.is_empty() {
        detail = format!("HTTP {}", status.as_u16());
    }
    Err(internal(format!(
        "ЮKassa ответила ошибкой HTTP {}: {detail}",
        status.as_u16()
    )))
}

/// Тело успешного ответа [response] как JSON типа `T`.
async fn parse<T: DeserializeOwned>(response: Response) -> Result<T, AppError> {
    let body = response.bytes().await.map_err(unavailable)?;
    serde_json::from_slice(&body)
        .map_err(|err| internal(format!("Некорректный ответ ЮKassa: {err}")))
}

/// Сбой сети или таймаут обращения к ЮKassa.
fn unavailable(err: reqwest::Error) -> AppError {
    internal(format!("ЮKassa недоступна: {err}"))
}

/// Сбой шлюза с описанием [message] для лога.
fn internal(message: impl Into<String>) -> AppError {
    AppError::Internal(anyhow::anyhow!(message.into()))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use athletica_core::ids::OrgId;
    use axum::Router;
    use axum::extract::Request;
    use axum::http::HeaderMap;
    use axum::routing::any;

    use super::*;

    /// Запрос, который получила заглушка: метод, путь с query, заголовки и тело.
    type Seen = Arc<Mutex<Vec<(String, String, HeaderMap, String)>>>;

    /// Шлюз поверх локальной заглушки API, отвечающей статусом [status] и телом [body]; запросы — в [Seen].
    async fn stub(status: u16, body: &'static str) -> (YookassaGateway, Seen) {
        let seen: Seen = Arc::default();
        let app = Router::new().fallback(any({
            let seen = seen.clone();
            move |request: Request| async move {
                let (parts, body_stream) = request.into_parts();
                let bytes = axum::body::to_bytes(body_stream, usize::MAX).await.unwrap();
                seen.lock().unwrap().push((
                    parts.method.to_string(),
                    parts.uri.to_string(),
                    parts.headers,
                    String::from_utf8(bytes.to_vec()).unwrap(),
                ));
                (StatusCode::from_u16(status).unwrap(), body)
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let config = YookassaConfig {
            shop_id: "shop".into(),
            secret_key: "secret".into(),
            return_url: "https://app.test/complete".into(),
            api_url: format!("http://{address}/v3"),
        };
        (YookassaGateway::new(&config).unwrap(), seen)
    }

    /// `Basic base64("shop:secret")`, как `YookassaConfig.basicAuthHeader`.
    const BASIC: &str = "Basic c2hvcDpzZWNyZXQ=";

    #[tokio::test]
    async fn create_payment_sends_kotlin_request_and_reads_confirmation_url() {
        let (gateway, seen) = stub(
            200,
            r#"{"id":"pay-1","status":"pending","paid":false,"amount":{"value":"1200.50","currency":"RUB"},
               "confirmation":{"type":"redirect","confirmation_url":"https://pay.test/1"}}"#,
        )
        .await;
        let request = PaymentCreateRequest {
            idempotency_key: "key-1".into(),
            amount: Money::new(120_050, Currency::Rub),
            description: "Пополнение".into(),
            org_id: OrgId::generate(),
        };
        let created = gateway.create_payment(&request).await.unwrap();
        assert_eq!(
            created,
            PaymentCreateResult {
                external_payment_id: "pay-1".into(),
                confirmation_url: "https://pay.test/1".into(),
            }
        );
        let seen = seen.lock().unwrap();
        let (method, uri, headers, body) = &seen[0];
        assert_eq!((method.as_str(), uri.as_str()), ("POST", "/v3/payments"));
        assert_eq!(headers["authorization"], BASIC);
        assert_eq!(headers["idempotence-key"], "key-1");
        assert_eq!(headers["content-type"], "application/json");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(body).unwrap(),
            json!({
                "amount": {"value": "1200.50", "currency": "RUB"},
                "confirmation": {"type": "redirect", "return_url": "https://app.test/complete"},
                "description": "Пополнение",
                "capture": true,
            })
        );
    }

    #[tokio::test]
    async fn create_payment_without_confirmation_url_fails() {
        let (gateway, _) = stub(
            200,
            r#"{"id":"pay-1","status":"pending","amount":{"value":"1.00","currency":"RUB"}}"#,
        )
        .await;
        let request = PaymentCreateRequest {
            idempotency_key: "k".into(),
            amount: Money::new(100, Currency::Rub),
            description: "d".into(),
            org_id: OrgId::generate(),
        };
        let error = gateway.create_payment(&request).await.unwrap_err();
        assert_eq!(error.code(), "INTERNAL_ERROR");
    }

    /// `YookassaPaymentGatewayTest`: оплаченный платёж — статус, сумма и валюта из ответа; идентификатор —
    /// один сегмент пути (`/` кодируется), Basic-аутентификация магазина.
    #[tokio::test]
    async fn paid_payment_has_status_amount_and_currency() {
        let (gateway, seen) = stub(
            200,
            r#"{"id":"p/1","status":"succeeded","paid":true,"amount":{"value":"1200.50","currency":"RUB"}}"#,
        )
        .await;
        let payment = gateway.payment("p/1").await.unwrap();
        assert_eq!(
            payment,
            Some(GatewayPayment {
                succeeded: true,
                amount: Money::new(120_050, Currency::Rub),
            })
        );
        let seen = seen.lock().unwrap();
        let (method, uri, headers, _) = &seen[0];
        assert_eq!(
            (method.as_str(), uri.as_str()),
            ("GET", "/v3/payments/p%2F1")
        );
        assert_eq!(headers["authorization"], BASIC);
    }

    #[tokio::test]
    async fn pending_payment_is_not_confirmed() {
        let (gateway, _) = stub(
            200,
            r#"{"id":"p1","status":"pending","amount":{"value":"10.00","currency":"RUB"}}"#,
        )
        .await;
        assert_eq!(
            gateway.payment("p1").await.unwrap().map(|it| it.succeeded),
            Some(false)
        );
    }

    #[tokio::test]
    async fn unknown_payment_is_none() {
        let (gateway, seen) = stub(404, r#"{"type":"error","code":"not_found"}"#).await;
        assert_eq!(gateway.payment("nope").await.unwrap(), None);
        for id in [".", ".."] {
            assert_eq!(gateway.payment(id).await.unwrap(), None);
        }
        assert_eq!(seen.lock().unwrap().len(), 1, "к списку платежей не ходим");
    }

    #[tokio::test]
    async fn other_api_error_and_bad_body_are_gateway_failures() {
        let (gateway, _) = stub(500, r#"{"type":"error","code":"internal_server_error"}"#).await;
        assert_eq!(
            gateway.payment("p1").await.unwrap_err().code(),
            "INTERNAL_ERROR"
        );
        let (gateway, _) = stub(200, "not json").await;
        assert_eq!(
            gateway.payment("p1").await.unwrap_err().code(),
            "INTERNAL_ERROR"
        );
    }

    #[test]
    fn amount_is_exact_minor_units() {
        assert_eq!(minor_units("1200.50", Currency::Rub).unwrap(), 120_050);
        assert_eq!(minor_units("15", Currency::Rub).unwrap(), 1_500);
        assert!(minor_units("1.005", Currency::Rub).is_err());
        assert!(minor_units("abc", Currency::Rub).is_err());
    }
}
