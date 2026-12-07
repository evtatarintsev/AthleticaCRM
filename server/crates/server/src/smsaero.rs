//! Клиент API SMS Aero v2 — аналог `infra/messaging/smsaero/SmsAeroApi.kt`: проверка настроек канала (`auth`,
//! `sign`) и отправка воркером доставки (`send`). Адрес API — `SMSAERO_API_URL`, на стенде e2e — заглушка. Учётные данные у каждой организации свои и уходят заголовком Basic; в журнал пишутся
//! метод, email и ответ SMS Aero, ключ — нет.

use std::time::Duration;

use serde_json::{Map, Value};

/// Таймаут запроса к SMS Aero.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Таймаут соединения.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Подписей на странице `/sign/list`.
const SIGN_PAGE_SIZE: usize = 50;
/// Предел перебора страниц подписей на случай зацикленной пагинации.
const MAX_SIGN_PAGES: u32 = 100;

/// Результат вызова API SMS Aero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmsAeroResult<T> {
    /// SMS Aero ответил `success: true`.
    Ok(T),
    /// SMS Aero ответил отказом (HTTP 4xx или `success: false`).
    Error {
        /// HTTP-статус.
        status: u16,
        /// Описание от SMS Aero.
        message: String,
    },
    /// SMS Aero недоступен: нет соединения или HTTP 5xx — запрос не выполнен.
    Unavailable,
    /// Запрос ушёл, но ответа нет (таймаут): SMS Aero мог его выполнить. Отдаёт только [`SmsAeroApi::send`]: для
    /// проверки настроек таймаут — та же недоступность.
    NoResponse,
}

/// Учётные данные аккаунта SMS Aero.
pub struct SmsAeroCredentials<'a> {
    /// Email аккаунта — логин API.
    pub email: &'a str,
    /// API-ключ — секрет.
    pub api_key: &'a str,
}

/// Подпись (имя отправителя) в аккаунте SMS Aero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmsAeroSign {
    /// Имя подписи.
    pub name: String,
    /// Одобрена ли модерацией.
    pub approved: bool,
}

/// Клиент API SMS Aero.
pub struct SmsAeroApi {
    /// Клиент HTTP.
    http: reqwest::Client,
    /// Адрес API без `/` в конце.
    base_url: String,
}

impl SmsAeroApi {
    /// Клиент API по адресу [base_url]; запросов при создании не делает.
    pub fn new(base_url: &str) -> anyhow::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(REQUEST_TIMEOUT)
                .build()?,
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Проверяет, что SMS Aero принимает учётные данные [credentials].
    pub async fn auth(&self, credentials: &SmsAeroCredentials<'_>) -> SmsAeroResult<()> {
        match self.call(credentials, "auth", None, None).await {
            SmsAeroResult::Ok(_) => SmsAeroResult::Ok(()),
            SmsAeroResult::Error { status, message } => SmsAeroResult::Error { status, message },
            SmsAeroResult::Unavailable | SmsAeroResult::NoResponse => SmsAeroResult::Unavailable,
        }
    }

    /// Подпись [name] аккаунта [credentials] с точным совпадением имени; `Ok(None)` — такой подписи нет. Перебирает
    /// страницы `/sign/list`, пока подпись не найдена или страницы не кончились.
    pub async fn sign(
        &self,
        credentials: &SmsAeroCredentials<'_>,
        name: &str,
    ) -> SmsAeroResult<Option<SmsAeroSign>> {
        for page in 1..=MAX_SIGN_PAGES {
            let data = match self.call(credentials, "sign/list", Some(page), None).await {
                SmsAeroResult::Ok(data) => data,
                SmsAeroResult::Error { status, message } => {
                    return SmsAeroResult::Error { status, message };
                }
                SmsAeroResult::Unavailable | SmsAeroResult::NoResponse => {
                    return SmsAeroResult::Unavailable;
                }
            };
            let signs = list_items(&data);
            if let Some(sign) = signs
                .iter()
                .find(|it| string_field(it, "name").as_deref() == Some(name))
            {
                return SmsAeroResult::Ok(Some(SmsAeroSign {
                    name: name.to_owned(),
                    approved: string_field(sign, "status").as_deref() == Some("1"),
                }));
            }
            if signs.is_empty() || !has_next_page(&data, signs.len()) {
                break;
            }
        }
        SmsAeroResult::Ok(None)
    }

    /// Отправляет текст [text] на номер [number] от подписи [sign]; результат — идентификатор сообщения.
    /// [`SmsAeroResult::NoResponse`] — SMS могло уйти, повтор рискует дублем.
    pub async fn send(
        &self,
        credentials: &SmsAeroCredentials<'_>,
        number: &str,
        text: &str,
        sign: &str,
    ) -> SmsAeroResult<String> {
        let body = serde_json::json!({"number": number, "text": text, "sign": sign});
        match self.call(credentials, "sms/send", None, Some(&body)).await {
            SmsAeroResult::Ok(data) => match data.as_object().and_then(|it| string_field(it, "id"))
            {
                Some(id) => SmsAeroResult::Ok(id),
                None => SmsAeroResult::Error {
                    status: 200,
                    message: "Нет id сообщения в ответе".into(),
                },
            },
            SmsAeroResult::Error { status, message } => SmsAeroResult::Error { status, message },
            SmsAeroResult::Unavailable => SmsAeroResult::Unavailable,
            SmsAeroResult::NoResponse => SmsAeroResult::NoResponse,
        }
    }

    /// Выполняет метод [method] с телом [body] (`None` — пустой объект) и страницей [page]; результат — поле
    /// `data`. Таймаут после отправки запроса — [`SmsAeroResult::NoResponse`].
    async fn call(
        &self,
        credentials: &SmsAeroCredentials<'_>,
        method: &str,
        page: Option<u32>,
        body: Option<&Value>,
    ) -> SmsAeroResult<Value> {
        let email = credentials.email;
        let query = page.map(|it| format!("?page={it}")).unwrap_or_default();
        let request = self
            .http
            .post(format!("{}/{method}{query}", self.base_url))
            .basic_auth(credentials.email, Some(credentials.api_key))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.map_or_else(|| "{}".to_owned(), Value::to_string));
        let answer = match request.send().await {
            Ok(response) => {
                let status = response.status().as_u16();
                response.text().await.map(|text| (status, text))
            }
            Err(err) => Err(err),
        };
        let (status, text) = match answer {
            Ok(answer) => answer,
            Err(err) => {
                let no_response = err.is_timeout() && !err.is_connect();
                let kind = if no_response {
                    "нет ответа"
                } else {
                    "недоступен"
                };
                tracing::warn!(
                    "SMS Aero {method} [{email}]: {kind} ({})",
                    err.without_url()
                );
                return if no_response {
                    SmsAeroResult::NoResponse
                } else {
                    SmsAeroResult::Unavailable
                };
            }
        };
        if status >= 500 {
            tracing::warn!("SMS Aero {method} [{email}]: HTTP {status}");
            return SmsAeroResult::Unavailable;
        }
        let result = parse(status, &text);
        if let SmsAeroResult::Error { status, message } = &result {
            tracing::warn!("SMS Aero {method} [{email}]: отказ {status} — {message}");
        }
        result
    }
}

/// Разбирает ответ `{success, data, message}` со статусом [status] и телом [text].
fn parse(status: u16, text: &str) -> SmsAeroResult<Value> {
    let Ok(Value::Object(envelope)) = serde_json::from_str::<Value>(text) else {
        return SmsAeroResult::Error {
            status,
            message: format!("HTTP {status}"),
        };
    };
    let success = envelope
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if status >= 400 || !success {
        return SmsAeroResult::Error {
            status,
            message: string_field(&envelope, "message").unwrap_or_else(|| format!("HTTP {status}")),
        };
    }
    SmsAeroResult::Ok(envelope.get("data").cloned().unwrap_or(Value::Null))
}

/// Элементы списка: массив `data` или объект с элементами под числовыми ключами (рядом с `links`).
fn list_items(data: &Value) -> Vec<&Map<String, Value>> {
    match data {
        Value::Array(items) => items.iter().filter_map(Value::as_object).collect(),
        Value::Object(fields) => fields
            .iter()
            .filter(|(key, _)| key.chars().all(|it| it.is_ascii_digit()))
            .filter_map(|(_, value)| value.as_object())
            .collect(),
        _ => Vec::new(),
    }
}

/// Есть ли следующая страница: ссылка `links.next`, а без ссылок — полная страница из [count] элементов.
fn has_next_page(data: &Value, count: usize) -> bool {
    match data.get("links").and_then(Value::as_object) {
        Some(links) => links.get("next").is_some_and(|it| !it.is_null()),
        None => count >= SIGN_PAGE_SIZE,
    }
}

/// Строковое значение поля [name] (число — тоже строкой); `None`, если поля нет или оно `null`.
fn string_field(fields: &Map<String, Value>, name: &str) -> Option<String> {
    match fields.get(name)? {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use super::*;
    use crate::telegram::tests::{closed_address, stub};

    const CREDENTIALS: SmsAeroCredentials<'static> = SmsAeroCredentials {
        email: "club@example.com",
        api_key: "key",
    };

    #[tokio::test]
    async fn sign_is_found_by_exact_name_on_next_page() {
        let (url, seen) = stub(|path: &str| {
            let body = if path.ends_with("page=1") {
                r#"{"success":true,"data":{"0":{"id":1,"name":"dinamo","status":1},"links":{"next":"/v2/sign/list?page=2"}},"message":null}"#
            } else {
                r#"{"success":true,"data":{"0":{"id":2,"name":"Dinamo","status":2},"links":{"self":"/v2/sign/list?page=2"}},"message":null}"#
            };
            (200, body.into())
        })
        .await;
        let api = SmsAeroApi::new(&format!("{url}/v2")).unwrap();
        assert_eq!(
            api.sign(&CREDENTIALS, "Dinamo").await,
            SmsAeroResult::Ok(Some(SmsAeroSign {
                name: "Dinamo".into(),
                approved: false
            }))
        );
        assert_eq!(
            *seen.lock().unwrap(),
            ["/v2/sign/list?page=1", "/v2/sign/list?page=2"]
        );
    }

    #[tokio::test]
    async fn auth_answers_and_failures() {
        let (url, _) = stub(|path: &str| match path {
            "/ok/auth" => (200, r#"{"success":true,"data":null,"message":null}"#.into()),
            "/denied/auth" => (
                401,
                r#"{"success":false,"data":null,"message":"Unauthorized"}"#.into(),
            ),
            "/refused/auth" => (200, r#"{"success":false,"message":"Нет доступа"}"#.into()),
            _ => (502, "Bad gateway".into()),
        })
        .await;
        let api = |path: &str| SmsAeroApi::new(&format!("{url}/{path}")).unwrap();
        assert_eq!(api("ok").auth(&CREDENTIALS).await, SmsAeroResult::Ok(()));
        assert_eq!(
            api("denied").auth(&CREDENTIALS).await,
            SmsAeroResult::Error {
                status: 401,
                message: "Unauthorized".into()
            }
        );
        assert_eq!(
            api("refused").auth(&CREDENTIALS).await,
            SmsAeroResult::Error {
                status: 200,
                message: "Нет доступа".into()
            }
        );
        assert_eq!(
            api("down").auth(&CREDENTIALS).await,
            SmsAeroResult::Unavailable
        );
        let closed = SmsAeroApi::new(&closed_address().await).unwrap();
        assert_eq!(closed.auth(&CREDENTIALS).await, SmsAeroResult::Unavailable);
        let unresolvable = SmsAeroApi::new("http://smsaero.invalid").unwrap();
        assert_eq!(
            unresolvable.auth(&CREDENTIALS).await,
            SmsAeroResult::Unavailable
        );
    }

    #[test]
    fn list_without_links_continues_only_when_full() {
        let data: Value = serde_json::from_str(r#"[{"name":"a","status":"1"}]"#).unwrap();
        assert_eq!(list_items(&data).len(), 1);
        assert!(!has_next_page(&data, 1));
        assert!(has_next_page(&data, SIGN_PAGE_SIZE));
    }
}
