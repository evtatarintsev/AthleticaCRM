//! Вход в кабинет звонком через `callcheck` sms.ru — `SmsRuApi` и `SmsRuCallCheck`. Ключ API платформы —
//! `SMSRU_API_ID`, адрес — `SMSRU_API_URL` (на стенде e2e — заглушка). Ключ входит в адрес запроса, поэтому
//! ошибки пишутся без адреса; номер — только последними 4 цифрами.

use std::time::Duration;

use domain::client_contacts::PhoneDigits;
use domain::clientapp::codes::{
    CALL_REGION_NOT_SUPPORTED, CallCheck, CallCheckStart, CallCheckStatus, ProviderFuture,
    call_check_supported, phone_tail,
};
use serde_json::{Map, Value};

use crate::telegram_gateway::content;

/// Таймаут соединения и ответа.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Проверка номера звонком через sms.ru: номера не из России в sms.ru не отправляются вовсе.
pub struct SmsRuCallCheck {
    /// HTTP-клиент.
    client: reqwest::Client,
    /// Ключ API платформы.
    api_id: String,
    /// Адрес API без `/` в конце.
    base_url: String,
}

impl SmsRuCallCheck {
    /// Проверка с ключом [api_id] через API по адресу [base_url].
    pub fn new(api_id: &str, base_url: &str) -> anyhow::Result<Self> {
        Ok(Self {
            client: reqwest::Client::builder()
                .connect_timeout(TIMEOUT)
                .timeout(TIMEOUT)
                .build()?,
            api_id: api_id.to_owned(),
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// `callcheck/add`: запускает проверку номера [phone] с IP человека [ip]; номер для звонка — только цифры.
    async fn add(&self, phone: &PhoneDigits, ip: Option<&str>) -> CallCheckStart {
        if !call_check_supported(phone) {
            return CallCheckStart::Failed(CALL_REGION_NOT_SUPPORTED.to_owned());
        }
        let response = match self
            .call(
                "callcheck/add",
                &[("phone", Some(phone.as_str())), ("ip", ip)],
            )
            .await
        {
            Ok(body) => body,
            Err(reason) => return failed_start(phone, reason),
        };
        let check_id = field(&response, "check_id");
        let call_phone = field(&response, "call_phone")
            .and_then(|it| PhoneDigits::from(&it))
            .map(|it| it.as_str().to_owned());
        match (check_id, call_phone) {
            (Some(check_id), Some(call_phone)) => CallCheckStart::Started {
                check_id,
                call_phone,
                call_phone_html: field(&response, "call_phone_html"),
            },
            _ => failed_start(phone, "NO_CHECK_ID".to_owned()),
        }
    }

    /// `callcheck/status`: статус проверки [check_id].
    async fn check_status(&self, check_id: &str) -> CallCheckStatus {
        let response = match self
            .call("callcheck/status", &[("check_id", Some(check_id))])
            .await
        {
            Ok(body) => body,
            Err(reason) => return failed_status(reason),
        };
        match field(&response, "check_status").as_deref() {
            Some("400") => CallCheckStatus::Pending,
            Some("401") => CallCheckStatus::Confirmed,
            Some("402") => CallCheckStatus::Expired,
            status => failed_status(format!("CHECK_STATUS {}", status.unwrap_or("null"))),
        }
    }

    /// Вызывает метод [method] с параметрами [params] (`None` не передаются); успех — `status = OK` и
    /// `status_code = 100`, иначе причина отказа.
    async fn call(
        &self,
        method: &str,
        params: &[(&str, Option<&str>)],
    ) -> Result<Map<String, Value>, String> {
        let query = [("api_id", Some(self.api_id.as_str())), ("json", Some("1"))];
        let url = url::Url::parse_with_params(
            &format!("{}/{method}", self.base_url),
            query
                .iter()
                .chain(params)
                .filter_map(|(name, value)| Some((*name, (*value)?))),
        )
        .map_err(|_| "BAD_URL".to_owned())?;
        let response = self.client.get(url).send().await;
        let answer = match response {
            Ok(response) => {
                let status = response.status().as_u16();
                response.text().await.map(|text| (status, text))
            }
            Err(err) => Err(err),
        };
        let (status, text) = answer.map_err(|err| {
            if err.is_timeout() && !err.is_connect() {
                "TIMEOUT".to_owned()
            } else {
                tracing::warn!("sms.ru {method}: {}", err.without_url());
                "UNAVAILABLE".to_owned()
            }
        })?;
        let Ok(Value::Object(body)) = serde_json::from_str::<Value>(&text) else {
            return Err(format!("HTTP {status}"));
        };
        if field(&body, "status").as_deref() != Some("OK")
            || field(&body, "status_code").as_deref() != Some("100")
        {
            let code = field(&body, "status_code").unwrap_or_else(|| format!("HTTP {status}"));
            return Err(match field(&body, "status_text") {
                Some(text) => format!("{code} {text}"),
                None => code,
            });
        }
        Ok(body)
    }
}

impl CallCheck for SmsRuCallCheck {
    fn start<'a>(
        &'a self,
        phone: &'a PhoneDigits,
        ip: Option<&'a str>,
    ) -> ProviderFuture<'a, CallCheckStart> {
        Box::pin(self.add(phone, ip))
    }

    fn status<'a>(&'a self, check_id: &'a str) -> ProviderFuture<'a, CallCheckStatus> {
        Box::pin(self.check_status(check_id))
    }
}

/// Строковое значение поля [name] (число — тоже строкой); `None`, если поля нет или оно `null`.
fn field(body: &Map<String, Value>, name: &str) -> Option<String> {
    body.get(name).and_then(content)
}

/// Исход «проверка не запущена» с причиной [reason]; пишет её в журнал с концом номера [phone].
fn failed_start(phone: &PhoneDigits, reason: String) -> CallCheckStart {
    tracing::error!(
        "sms.ru callcheck/add: проверка *{} не запущена ({reason})",
        phone_tail(phone)
    );
    CallCheckStart::Failed(reason)
}

/// Исход «статус не получен» с причиной [reason].
fn failed_status(reason: String) -> CallCheckStatus {
    tracing::warn!("sms.ru callcheck/status: статус не получен ({reason})");
    CallCheckStatus::Failed(reason)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
mod tests {
    use super::*;
    use crate::telegram::tests::{closed_address, stub};

    fn phone() -> PhoneDigits {
        PhoneDigits::from("+7 903 123-45-67").unwrap()
    }

    #[tokio::test]
    async fn add_starts_check_with_digits_of_call_phone() {
        let (url, seen) = stub(|_: &str| {
            (200, r#"{"status":"OK","status_code":100,"check_id":"c-1","call_phone":"+7 (800) 500-00-00","call_phone_html":"<a>8800</a>"}"#.into())
        })
        .await;
        let check = SmsRuCallCheck::new("key", &format!("{url}/")).unwrap();

        assert_eq!(
            check.start(&phone(), Some("10.0.0.1")).await,
            CallCheckStart::Started {
                check_id: "c-1".into(),
                call_phone: "78005000000".into(),
                call_phone_html: Some("<a>8800</a>".into()),
            }
        );
        assert_eq!(
            seen.lock().unwrap()[0],
            "/callcheck/add?api_id=key&json=1&phone=79031234567&ip=10.0.0.1"
        );
    }

    #[tokio::test]
    async fn add_failures_carry_reason_and_foreign_number_is_not_sent() {
        let (url, seen) = stub(|path: &str| {
            if path.contains("ip=1") {
                (
                    200,
                    r#"{"status":"ERROR","status_code":200,"status_text":"Неправильный api_id"}"#
                        .into(),
                )
            } else if path.contains("ip=2") {
                (200, r#"{"status":"OK","status_code":"100"}"#.into())
            } else {
                (502, "<html>".into())
            }
        })
        .await;
        let check = SmsRuCallCheck::new("key", &url).unwrap();
        let reason = |start| match start {
            CallCheckStart::Failed(reason) => reason,
            CallCheckStart::Started { .. } => panic!("запущена"),
        };
        assert_eq!(
            reason(check.start(&phone(), Some("1")).await),
            "200 Неправильный api_id"
        );
        assert_eq!(
            reason(check.start(&phone(), Some("2")).await),
            "NO_CHECK_ID"
        );
        assert_eq!(reason(check.start(&phone(), None).await), "HTTP 502");
        let kazakhstan = PhoneDigits::from("+7 701 123-45-67").unwrap();
        assert_eq!(
            reason(check.start(&kazakhstan, None).await),
            CALL_REGION_NOT_SUPPORTED
        );
        assert_eq!(seen.lock().unwrap().len(), 3);

        let check = SmsRuCallCheck::new("key", &closed_address().await).unwrap();
        assert_eq!(reason(check.start(&phone(), None).await), "UNAVAILABLE");
    }

    #[tokio::test]
    async fn status_maps_check_status_codes() {
        let (url, _) = stub(|path: &str| {
            let status = path.rsplit('=').next().unwrap().to_owned();
            (
                200,
                format!(r#"{{"status":"OK","status_code":100,"check_status":{status}}}"#),
            )
        })
        .await;
        let check = SmsRuCallCheck::new("key", &url).unwrap();
        assert_eq!(check.status("400").await, CallCheckStatus::Pending);
        assert_eq!(check.status("401").await, CallCheckStatus::Confirmed);
        assert_eq!(check.status("402").await, CallCheckStatus::Expired);
        assert_eq!(
            check.status("403").await,
            CallCheckStatus::Failed("CHECK_STATUS 403".into())
        );
    }
}
