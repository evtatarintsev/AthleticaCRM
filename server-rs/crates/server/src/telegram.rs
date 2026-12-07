//! Клиент Telegram Bot API — аналог `infra/messaging/telegram` (`TelegramBotApi`, `TelegramModels`,
//! `TelegramProxy`): проверка токена (`getMe`) и методы воркеров — опрос (`getUpdates`, `deleteWebhook`) и отправка
//! (`sendMessage`). Адрес API — `TELEGRAM_BOT_API_URL`, на стенде e2e — заглушка; прокси — `TELEGRAM_PROXIES`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::Context;
use athletica_core::errors::AppError;
use percent_encoding::percent_decode_str;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Таймаут соединения с прокси или Bot API: отказавший прокси не должен надолго задерживать запрос.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Таймаут запроса Bot API по умолчанию.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Вид исходящего прокси.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelegramProxyType {
    /// HTTP-прокси (CONNECT).
    Http,
    /// SOCKS5-прокси; имена хостов разрешает прокси, как у OkHttp.
    Socks5,
}

/// Исходящий прокси для запросов к Bot API.
#[derive(Clone, PartialEq, Eq)]
pub struct TelegramProxy {
    /// Вид прокси.
    pub kind: TelegramProxyType,
    /// Хост прокси.
    pub host: String,
    /// Порт прокси.
    pub port: u16,
    /// Логин и пароль; `None` — прокси без аутентификации.
    pub credentials: Option<(String, String)>,
}

impl std::fmt::Debug for TelegramProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramProxy")
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.credentials.as_ref().map(|it| &it.0))
            .finish_non_exhaustive()
    }
}

impl TelegramProxy {
    /// Список прокси из строки [raw] — URL через запятую, например `socks5://user:pass@host:1080,http://host2:3128`;
    /// пустая строка — пустой список (прямой доступ). Неизвестная схема, нет хоста или явного порта — ошибка с
    /// записью без пароля.
    pub fn parse_list(raw: &str) -> anyhow::Result<Vec<Self>> {
        raw.split(',')
            .map(str::trim)
            .filter(|it| !it.is_empty())
            .map(Self::parse)
            .collect()
    }

    /// Одна запись прокси [entry].
    fn parse(entry: &str) -> anyhow::Result<Self> {
        let (scheme, rest) = entry
            .split_once("://")
            .with_context(|| format!("Некорректная запись прокси Telegram: {}", masked(entry)))?;
        let kind = match scheme.to_ascii_lowercase().as_str() {
            "http" => TelegramProxyType::Http,
            "socks5" => TelegramProxyType::Socks5,
            _ => anyhow::bail!("Неизвестный тип прокси Telegram: {}", masked(entry)),
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let (user_info, host_port) = match authority.rsplit_once('@') {
            Some((info, host_port)) => (Some(info), host_port),
            None => (None, authority),
        };
        let (host, port) = host_port
            .rsplit_once(':')
            .and_then(|(host, port)| Some((host, port.parse::<u16>().ok()?)))
            .filter(|(host, port)| !host.trim().is_empty() && *port > 0)
            .with_context(|| {
                format!(
                    "В записи прокси Telegram нет хоста или порта: {}",
                    masked(entry)
                )
            })?;
        let credentials = user_info.map(|info| {
            let (username, password) = info.split_once(':').unwrap_or((info, ""));
            (decoded(username), decoded(password))
        });
        Ok(Self {
            kind,
            host: host.to_owned(),
            port,
            credentials,
        })
    }

    /// Прокси `reqwest` с логином и паролем, если они заданы.
    fn to_reqwest(&self) -> anyhow::Result<reqwest::Proxy> {
        let scheme = match self.kind {
            TelegramProxyType::Http => "http",
            TelegramProxyType::Socks5 => "socks5h",
        };
        let proxy = reqwest::Proxy::all(format!("{scheme}://{}:{}", self.host, self.port))
            .context("Некорректный адрес прокси Telegram")?;
        Ok(match &self.credentials {
            Some((username, password)) => proxy.basic_auth(username, password),
            None => proxy,
        })
    }
}

/// Логин или пароль прокси без percent-encoding; `+` — пробел, как `URLDecoder` в Kotlin.
fn decoded(value: &str) -> String {
    percent_decode_str(&value.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

/// Запись прокси [entry] без пароля (до последней `@`: в пароле может быть `@`) — для сообщений об ошибке.
fn masked(entry: &str) -> String {
    let Some(start) = entry.find("//").map(|it| it + 2) else {
        return entry.to_owned();
    };
    let Some(at) = entry[start..].rfind('@').map(|it| it + start) else {
        return entry.to_owned();
    };
    match entry[start..at].find(':') {
        Some(colon) if !entry[start..start + colon].contains('/') => {
            format!("{}:***{}", &entry[..start + colon], &entry[at..])
        }
        _ => entry.to_owned(),
    }
}

/// Результат вызова Bot API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelegramResult<T> {
    /// Bot API ответил `ok = true` со значением.
    Ok(T),
    /// Bot API ответил ошибкой (`ok = false` или не JSON): `status` — `error_code` или HTTP-статус. Это ответ, а
    /// не сбой прокси.
    Error {
        /// `error_code` Bot API или HTTP-статус.
        status: u16,
        /// Описание от Bot API.
        description: String,
    },
    /// Запрос не удалось выполнить ни через один прокси (сеть, таймаут).
    Unavailable,
}

/// Пользователь или бот Telegram (`User`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TgUser {
    /// Идентификатор пользователя.
    pub id: i64,
    /// Имя.
    #[serde(default)]
    pub first_name: String,
    /// Фамилия.
    #[serde(default)]
    pub last_name: Option<String>,
    /// Имя пользователя без `@`.
    #[serde(default)]
    pub username: Option<String>,
}

/// Чат Telegram (`Chat`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TgChat {
    /// Идентификатор чата.
    pub id: i64,
    /// Вид чата: `private`, `group`, `supergroup` или `channel`.
    #[serde(rename = "type")]
    pub kind: String,
}

/// Контакт, присланный в сообщении (`Contact`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TgContact {
    /// Номер телефона.
    pub phone_number: String,
    /// Владелец номера, если он пользователь Telegram.
    #[serde(default)]
    pub user_id: Option<i64>,
}

/// Сообщение Telegram (`Message`). Вложения хранятся как JSON: важен только факт их наличия — медиа в CRM не
/// загружаются.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TgMessage {
    /// Идентификатор сообщения в чате.
    pub message_id: i64,
    /// Отправитель.
    #[serde(default)]
    pub from: Option<TgUser>,
    /// Чат сообщения.
    pub chat: TgChat,
    /// Текст.
    #[serde(default)]
    pub text: Option<String>,
    /// Подпись к вложению.
    #[serde(default)]
    pub caption: Option<String>,
    /// Присланный контакт.
    #[serde(default)]
    pub contact: Option<TgContact>,
    /// Фото.
    #[serde(default)]
    pub photo: Option<Value>,
    /// Видео.
    #[serde(default)]
    pub video: Option<Value>,
    /// Видеосообщение.
    #[serde(default)]
    pub video_note: Option<Value>,
    /// Голосовое сообщение.
    #[serde(default)]
    pub voice: Option<Value>,
    /// Аудио.
    #[serde(default)]
    pub audio: Option<Value>,
    /// Документ.
    #[serde(default)]
    pub document: Option<Value>,
    /// Стикер.
    #[serde(default)]
    pub sticker: Option<Value>,
    /// Геопозиция.
    #[serde(default)]
    pub location: Option<Value>,
}

/// Обновление из `getUpdates` (`Update`): нужны только новые сообщения.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TgUpdate {
    /// Номер обновления.
    pub update_id: i64,
    /// Новое сообщение.
    #[serde(default)]
    pub message: Option<TgMessage>,
}

/// Клавиатура бота в ответе (`reply_markup`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TgReplyMarkup {
    /// Одна кнопка с текстом, запрашивающая контакт пользователя.
    RequestContact(String),
    /// Убрать ранее показанную клавиатуру.
    Remove,
}

impl TgReplyMarkup {
    /// JSON-представление клавиатуры.
    fn to_json(&self) -> Value {
        match self {
            Self::RequestContact(text) => json!({
                "keyboard": [[{"text": text, "request_contact": true}]],
                "resize_keyboard": true,
                "one_time_keyboard": true,
            }),
            Self::Remove => json!({"remove_keyboard": true}),
        }
    }
}

/// Конверт ответа Bot API.
#[derive(Deserialize)]
struct Envelope {
    /// Успех вызова.
    #[serde(default)]
    ok: Option<bool>,
    /// Результат при успехе.
    #[serde(default)]
    result: Option<serde_json::Value>,
    /// Код ошибки.
    #[serde(default)]
    error_code: Option<serde_json::Value>,
    /// Описание ошибки.
    #[serde(default)]
    description: Option<serde_json::Value>,
}

/// Клиент Bot API: по HTTP-клиенту на каждый прокси (или один прямой); запрос идёт через последний удачный, при
/// сетевой ошибке или таймауте — через следующие по кругу. Ответ с ошибкой от Bot API перебор не запускает. Токен
/// входит в URL, поэтому в журнал пишется только имя метода, а ошибки — без адреса.
pub struct TelegramBotApi {
    /// Клиенты по прокси.
    clients: Vec<reqwest::Client>,
    /// Индекс последнего удачного клиента.
    current: AtomicUsize,
    /// Адрес Bot API без `/` в конце.
    base_url: String,
}

impl TelegramBotApi {
    /// Клиент через прокси [proxies] (пусто — напрямую) к Bot API по адресу [base_url].
    pub fn new(proxies: &[TelegramProxy], base_url: &str) -> anyhow::Result<Self> {
        Ok(Self {
            clients: proxy_clients(proxies, REQUEST_TIMEOUT)?,
            current: AtomicUsize::new(0),
            base_url: base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Сведения о боте с токеном [token]; проверяет, что токен действителен. Негодный `result` — ошибка сервера.
    pub async fn get_me(&self, token: &str) -> Result<TelegramResult<TgUser>, AppError> {
        self.call(token, "getMe", &json!({}), REQUEST_TIMEOUT).await
    }

    /// Обновления бота начиная с [offset]: long-poll до [timeout_seconds] секунд, не больше [limit] штук, только
    /// новые сообщения.
    pub async fn get_updates(
        &self,
        token: &str,
        offset: i64,
        timeout_seconds: u64,
        limit: i64,
    ) -> Result<TelegramResult<Vec<TgUpdate>>, AppError> {
        let body = json!({
            "offset": offset,
            "timeout": timeout_seconds,
            "limit": limit,
            "allowed_updates": ["message"],
        });
        let timeout = Duration::from_secs(timeout_seconds + 10);
        self.call(token, "getUpdates", &body, timeout).await
    }

    /// Отправляет текст [text] в чат [chat_id], при необходимости с клавиатурой [markup].
    pub async fn send_message(
        &self,
        token: &str,
        chat_id: &str,
        text: &str,
        markup: Option<&TgReplyMarkup>,
    ) -> Result<TelegramResult<TgMessage>, AppError> {
        let mut body = json!({"chat_id": chat_id, "text": text});
        if let Some(markup) = markup {
            body["reply_markup"] = markup.to_json();
        }
        self.call(token, "sendMessage", &body, REQUEST_TIMEOUT)
            .await
    }

    /// Снимает вебхук бота, если он был задан: иначе `getUpdates` отвечает 409. Накопленные обновления сохраняются.
    pub async fn delete_webhook(&self, token: &str) -> Result<TelegramResult<bool>, AppError> {
        let body = json!({"drop_pending_updates": false});
        self.call(token, "deleteWebhook", &body, REQUEST_TIMEOUT)
            .await
    }

    /// Выполняет метод [method] с телом [body] и таймаутом [timeout], перебирая клиенты при сетевых ошибках.
    async fn call<T: DeserializeOwned>(
        &self,
        token: &str,
        method: &str,
        body: &Value,
        timeout: Duration,
    ) -> Result<TelegramResult<T>, AppError> {
        let start = self.current.load(Ordering::Relaxed);
        for attempt in 0..self.clients.len() {
            let index = (start + attempt) % self.clients.len();
            let response = self.clients[index]
                .post(format!("{}/bot{token}/{method}", self.base_url))
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(body.to_string())
                .timeout(timeout)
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
                Err(err) => {
                    tracing::warn!(
                        "Telegram {method}: клиент #{index} недоступен ({})",
                        err.without_url()
                    );
                }
            }
        }
        tracing::warn!("Telegram {method}: ни один прокси не ответил");
        Ok(TelegramResult::Unavailable)
    }
}

/// HTTP-клиенты к Telegram по одному на прокси [proxies] (пусто — один прямой) с таймаутом запроса
/// [request_timeout] — `createTelegramHttpClients`: общие у Bot API и Gateway API.
pub(crate) fn proxy_clients(
    proxies: &[TelegramProxy],
    request_timeout: Duration,
) -> anyhow::Result<Vec<reqwest::Client>> {
    let client = |proxy: Option<&TelegramProxy>| -> anyhow::Result<reqwest::Client> {
        let builder = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(request_timeout);
        Ok(match proxy {
            Some(proxy) => builder.proxy(proxy.to_reqwest()?),
            None => builder,
        }
        .build()?)
    };
    if proxies.is_empty() {
        return Ok(vec![client(None)?]);
    }
    proxies.iter().map(|it| client(Some(it))).collect()
}

/// Разбирает ответ Bot API со статусом [status] и телом [text].
fn parse<T: DeserializeOwned>(status: u16, text: &str) -> Result<TelegramResult<T>, AppError> {
    let fallback = || TelegramResult::Error {
        status,
        description: format!("HTTP {status}"),
    };
    let Ok(envelope) = serde_json::from_str::<Envelope>(text) else {
        return Ok(fallback());
    };
    match (envelope.ok, envelope.result) {
        (Some(true), Some(result)) if !result.is_null() => serde_json::from_value(result)
            .map(TelegramResult::Ok)
            .map_err(|err| AppError::Internal(anyhow::anyhow!("Негодный ответ Bot API: {err}"))),
        _ => Ok(TelegramResult::Error {
            status: envelope
                .error_code
                .and_then(|it| it.as_u64())
                .and_then(|it| u16::try_from(it).ok())
                .unwrap_or(status),
            description: envelope
                .description
                .and_then(|it| it.as_str().map(str::to_owned))
                .unwrap_or_else(|| format!("HTTP {status}")),
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "тесты")]
pub(crate) mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::Request;
    use axum::http::StatusCode;
    use axum::routing::any;

    use super::*;

    /// Локальная заглушка HTTP: отвечает статусом и телом из [answer] по пути запроса; пути — в возвращаемом списке.
    pub(crate) async fn stub(
        answer: impl Fn(&str) -> (u16, String) + Clone + Send + Sync + 'static,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let app = Router::new().fallback(any({
            let seen = seen.clone();
            move |request: Request| async move {
                let path = request.uri().to_string();
                seen.lock().unwrap().push(path.clone());
                let (status, body) = answer(&path);
                (StatusCode::from_u16(status).unwrap(), body)
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}"), seen)
    }

    /// Локальная заглушка HTTP: отвечает статусом и телом из [answer] по пути и телу запроса; пары «путь, тело» —
    /// в возвращаемом списке.
    pub(crate) async fn stub_with_bodies(
        answer: impl Fn(&str, &str) -> (u16, String) + Clone + Send + Sync + 'static,
    ) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
        let seen: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let app = Router::new().fallback(any({
            let seen = seen.clone();
            move |request: Request| async move {
                let path = request.uri().to_string();
                let body = axum::body::to_bytes(request.into_body(), usize::MAX)
                    .await
                    .unwrap();
                let body = String::from_utf8(body.to_vec()).unwrap();
                seen.lock().unwrap().push((path.clone(), body.clone()));
                let (status, answer) = answer(&path, &body);
                (StatusCode::from_u16(status).unwrap(), answer)
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}"), seen)
    }

    /// Адрес, на котором никто не слушает.
    pub(crate) async fn closed_address() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        format!("http://{address}")
    }

    #[test]
    fn proxies_are_parsed_like_kotlin() {
        assert!(TelegramProxy::parse_list("  ").unwrap().is_empty());
        assert_eq!(
            TelegramProxy::parse_list("http://proxy.local:3128").unwrap(),
            [TelegramProxy {
                kind: TelegramProxyType::Http,
                host: "proxy.local".into(),
                port: 3128,
                credentials: None,
            }]
        );
        assert_eq!(
            TelegramProxy::parse_list("socks5://user:p%40ss+1@10.0.0.1:1080, HTTP://h2:80")
                .unwrap(),
            [
                TelegramProxy {
                    kind: TelegramProxyType::Socks5,
                    host: "10.0.0.1".into(),
                    port: 1080,
                    credentials: Some(("user".into(), "p@ss 1".into())),
                },
                TelegramProxy {
                    kind: TelegramProxyType::Http,
                    host: "h2".into(),
                    port: 80,
                    credentials: None,
                },
            ]
        );
        for raw in [
            "garbage",
            "ftp://h:21",
            "http://host",
            "socks5://u:secret@:1080",
            "socks5://u:secret@host",
            "socks5://u:top@secret@host",
        ] {
            let error = TelegramProxy::parse_list(raw).unwrap_err().to_string();
            assert!(!error.trim().is_empty());
            assert!(!error.contains("secret"), "{error}");
        }
        let proxy = TelegramProxy::parse_list("socks5://u:secret@h:1").unwrap();
        assert!(!format!("{proxy:?}").contains("secret"));
        assert!(proxy[0].to_reqwest().is_ok());
    }

    #[tokio::test]
    async fn get_me_reads_username_and_errors_without_rotation() {
        let (url, seen) = stub(|path: &str| {
            if path.contains("bad") {
                (401, r#"{"ok":false,"error_code":401,"description":"Unauthorized"}"#.into())
            } else if path.contains("html") {
                (502, "<html>".into())
            } else {
                (200, r#"{"ok":true,"result":{"id":1,"is_bot":true,"first_name":"Club","username":"club_bot"}}"#.into())
            }
        })
        .await;
        let api = TelegramBotApi::new(&[], &url).unwrap();
        assert_eq!(
            api.get_me("1:token").await.unwrap(),
            TelegramResult::Ok(TgUser {
                id: 1,
                first_name: "Club".into(),
                last_name: None,
                username: Some("club_bot".into())
            })
        );
        assert_eq!(
            api.get_me("1:bad").await.unwrap(),
            TelegramResult::Error {
                status: 401,
                description: "Unauthorized".into()
            }
        );
        assert_eq!(
            api.get_me("1:html").await.unwrap(),
            TelegramResult::Error {
                status: 502,
                description: "HTTP 502".into()
            }
        );
        assert_eq!(seen.lock().unwrap()[0], "/bot1:token/getMe");
    }

    /// Первый прокси не отвечает — запрос идёт через следующий, и он становится основным; все недоступны —
    /// `Unavailable`.
    #[tokio::test]
    async fn failed_proxy_rotates_to_next_and_it_becomes_current() {
        let (url, seen) = stub(|_: &str| (200, r#"{"ok":true,"result":{"id":1}}"#.into())).await;
        let address = |url: &str| -> TelegramProxy {
            let (host, port) = url.trim_start_matches("http://").rsplit_once(':').unwrap();
            TelegramProxy {
                kind: TelegramProxyType::Http,
                host: host.into(),
                port: port.parse().unwrap(),
                credentials: None,
            }
        };
        let dead = address(&closed_address().await);
        let api = TelegramBotApi::new(&[dead.clone(), address(&url)], "http://api.telegram.test")
            .unwrap();
        for _ in 0..2 {
            assert!(matches!(
                api.get_me("1:t").await.unwrap(),
                TelegramResult::Ok(_)
            ));
        }
        assert_eq!(api.current.load(Ordering::Relaxed), 1);
        assert_eq!(seen.lock().unwrap().len(), 2);

        let api = TelegramBotApi::new(&[dead], "http://api.telegram.test").unwrap();
        assert_eq!(
            api.get_me("1:t").await.unwrap(),
            TelegramResult::Unavailable
        );
    }
}
