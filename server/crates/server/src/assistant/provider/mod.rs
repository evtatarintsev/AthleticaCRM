//! Клиент языковой модели — аналог `assistant/provider/` Kotlin поверх Koog 1.3 (design.md: свой тонкий клиент
//! на reqwest без аналогов Koog). Сообщения [`Message`] сериализуются в формате kotlinx `List<Message>` Koog, в
//! котором хранится `assistant_messages.provider_history`; модель — трейт [`ChatModel`] с реализациями
//! OpenAI-совместимого Chat Completions ([`openai`]: OpenAI, OpenRouter, DeepSeek) и Anthropic Messages
//! ([`anthropic`]); провайдер выбирается по `AI_*` ([`connect`], аналог `AssistantConnection`); цикл инструментов
//! хода — [`runner`]. Системное время здесь — только метаданные сообщений (`metaInfo.timestamp`), как
//! `Clock.System` у Koog (исключение `check-clock-rs`).

pub mod anthropic;
pub mod openai;
pub mod runner;
#[cfg(test)]
pub(crate) mod scripted;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use athletica_core::time::Instant;
use athletica_core::values::kotlin_trim;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::AiConfig;

/// Таймаут соединения — `ConnectionTimeoutConfig` Koog по умолчанию.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(60);
/// Таймаут запроса — `ConnectionTimeoutConfig` Koog по умолчанию (900 с); ход ограничивает свой срок сам.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(900);

/// Сообщение диалога с моделью; serde — формат kotlinx `ai.koog.prompt.message.Message` (дискриминатор `type`,
/// значения по умолчанию не пишутся, неизвестные поля чтение пропускает).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// Инструкция модели.
    #[serde(rename = "ai.koog.prompt.message.Message.System")]
    System {
        /// Части — только текст.
        parts: Vec<Part>,
        /// Метаданные.
        #[serde(rename = "metaInfo")]
        meta: MetaInfo,
    },
    /// Сообщение пользователя или результаты инструментов.
    #[serde(rename = "ai.koog.prompt.message.Message.User")]
    User {
        /// Текст, изображения, результаты инструментов.
        parts: Vec<Part>,
        /// Метаданные.
        #[serde(rename = "metaInfo")]
        meta: MetaInfo,
    },
    /// Ответ модели.
    #[serde(rename = "ai.koog.prompt.message.Message.Assistant")]
    Assistant {
        /// Текст и вызовы инструментов.
        parts: Vec<Part>,
        /// Метаданные с расходом токенов.
        #[serde(rename = "metaInfo")]
        meta: MetaInfo,
        /// Причина остановки по данным провайдера.
        #[serde(
            rename = "finishReason",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        finish_reason: Option<String>,
    },
}

impl Message {
    /// Инструкция [text] с текущим моментом.
    pub fn system(text: impl Into<String>) -> Self {
        Self::System {
            parts: vec![Part::text(text)],
            meta: MetaInfo::now(),
        }
    }

    /// Сообщение пользователя из частей [parts] с текущим моментом.
    pub fn user(parts: Vec<Part>) -> Self {
        Self::User {
            parts,
            meta: MetaInfo::now(),
        }
    }

    /// Части сообщения.
    pub fn parts(&self) -> &[Part] {
        match self {
            Self::System { parts, .. }
            | Self::User { parts, .. }
            | Self::Assistant { parts, .. } => parts,
        }
    }
}

/// Метаданные сообщения — `RequestMetaInfo`/`ResponseMetaInfo` Koog; токены есть только у ответа модели.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaInfo {
    /// Момент создания сообщения (системное время).
    pub timestamp: Instant,
    /// Всего токенов.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_tokens_count: Option<i64>,
    /// Токенов запроса.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_count: Option<i64>,
    /// Токенов ответа.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens_count: Option<i64>,
}

impl MetaInfo {
    /// Метаданные без токенов на текущий момент.
    pub fn now() -> Self {
        Self {
            timestamp: Instant(Timestamp::now()),
            total_tokens_count: None,
            input_tokens_count: None,
            output_tokens_count: None,
        }
    }
}

/// Часть сообщения — `ai.koog.prompt.message.MessagePart`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Part {
    /// Текст.
    #[serde(rename = "ai.koog.prompt.message.MessagePart.Text")]
    Text {
        /// Текст.
        text: String,
    },
    /// Вызов инструмента моделью.
    #[serde(rename = "ai.koog.prompt.message.MessagePart.Tool.Call")]
    ToolCall {
        /// Идентификатор вызова у провайдера.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Имя инструмента.
        tool: String,
        /// Аргументы — JSON-объект строкой.
        args: String,
    },
    /// Результат инструмента для модели.
    #[serde(rename = "ai.koog.prompt.message.MessagePart.Tool.Result")]
    ToolResult {
        /// Идентификатор вызова, на который это ответ.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// Имя инструмента.
        tool: String,
        /// Содержимое — текстовые части.
        parts: Vec<Part>,
        /// Инструмент не выполнен.
        #[serde(
            rename = "isError",
            default,
            skip_serializing_if = "std::ops::Not::not"
        )]
        is_error: bool,
    },
    /// Изображение (распознавание фото); в историю не попадает и не сериализуется.
    #[serde(skip)]
    Image {
        /// Байты файла.
        data: Vec<u8>,
        /// MIME-тип, например `image/png`.
        mime_type: String,
    },
    /// Часть, которую клиент не использует (рассуждения, вложения истории Kotlin): в запрос не уходит.
    #[serde(other, skip_serializing)]
    Unsupported,
}

impl Part {
    /// Текстовая часть [text].
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text { text: text.into() }
    }
}

/// Текст частей [parts] подряд, без разделителя — `MessagePart.Tool.Result.output` Koog.
pub fn output(parts: &[Part]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            Part::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Аргументы вызова [args] как JSON-объект — `MessagePart.Tool.Call.argsJson` Koog.
pub fn args_object(args: &str) -> Result<Map<String, Value>, serde_json::Error> {
    serde_json::from_str(args)
}

/// Описание инструмента для модели — `ToolDescriptor` Koog.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDescriptor {
    /// Имя.
    pub name: String,
    /// Назначение для модели.
    pub description: String,
    /// JSON Schema аргументов (`{"type":"object","properties":…,"required":…}`) — и OpenAI `parameters`, и
    /// Anthropic `input_schema`.
    pub parameters: Value,
}

/// Запрос к модели.
#[derive(Debug, Clone, Copy)]
pub struct ChatRequest<'a> {
    /// Сообщения по порядку.
    pub messages: &'a [Message],
    /// Доступные инструменты.
    pub tools: &'a [ToolDescriptor],
    /// Предел ответа в токенах; `None` — по умолчанию провайдера (у Anthropic — 2048, как у Koog).
    pub max_tokens: Option<u32>,
    /// Выключить рассуждения DeepSeek (`thinking: disabled`) — ход ассистента; прочие провайдеры не меняются.
    pub disable_thinking: bool,
}

/// Сбой обращения к модели. Текст ответа провайдера не хранится: в нём могут быть данные клиентов.
#[derive(Debug)]
pub enum ModelError {
    /// Нет соединения, таймаут или обрыв.
    Transport(reqwest::Error),
    /// Провайдер ответил статусом вне 2xx.
    Status(u16),
    /// Ответ не разобран или запрос не собран.
    Decode(String),
}

impl ModelError {
    /// Вид сбоя для журнала, без содержимого запроса и ответа.
    pub fn kind(&self) -> String {
        match self {
            Self::Transport(err) if err.is_timeout() => "timeout".into(),
            Self::Transport(_) => "transport".into(),
            Self::Status(status) => format!("status {status}"),
            Self::Decode(_) => "decode".into(),
        }
    }
}

/// Ответ модели — `Message::Assistant`.
pub type ModelFuture<'a> = Pin<Box<dyn Future<Output = Result<Message, ModelError>> + Send + 'a>>;

/// Языковая модель — `PromptExecutor` Koog с выбранной моделью.
pub trait ChatModel: Send + Sync {
    /// Ответ модели (`Message::Assistant`) на запрос [request].
    fn execute<'a>(&'a self, request: ChatRequest<'a>) -> ModelFuture<'a>;
}

/// Подключение по настройкам [config] раздела [path] (`assistant` или `assistant.recognition`) — аналог
/// `AssistantConnection.from`: без модели или ключа и с неизвестным провайдером — `None` (CRM работает без AI;
/// если что-то задано, пишется предупреждение). Ключ — как есть, модель и провайдер — без пробелов по краям;
/// адрес [`AiConfig::base_url`] действует только для `openai`.
pub fn connect(config: &AiConfig, path: &str) -> anyhow::Result<Option<Arc<dyn ChatModel>>> {
    let model = create(config)?;
    let blank = |value: &str| kotlin_trim(value).is_empty();
    if model.is_none()
        && !(blank(&config.provider) && blank(&config.model) && blank(&config.api_key))
    {
        tracing::warn!(
            "Assistant connection {path} unavailable: incomplete configuration or unsupported provider"
        );
    }
    Ok(model)
}

/// Модель по [config] или `None`.
fn create(config: &AiConfig) -> anyhow::Result<Option<Arc<dyn ChatModel>>> {
    let model = kotlin_trim(&config.model);
    let key = &config.api_key;
    if model.is_empty() || kotlin_trim(key).is_empty() {
        return Ok(None);
    }
    let base_url = Some(kotlin_trim(&config.base_url)).filter(|url| !url.is_empty());
    let chat: Arc<dyn ChatModel> = match kotlin_trim(&config.provider).to_lowercase().as_str() {
        "openai" => Arc::new(openai::OpenAiModel::new(
            openai::Dialect::OpenAi,
            base_url,
            key,
            model,
        )?),
        "openrouter" => Arc::new(openai::OpenAiModel::new(
            openai::Dialect::OpenRouter,
            None,
            key,
            model,
        )?),
        "deepseek" => Arc::new(openai::OpenAiModel::new(
            openai::Dialect::DeepSeek,
            None,
            key,
            model,
        )?),
        "anthropic" => Arc::new(anthropic::AnthropicModel::new(None, key, model)?),
        _ => return Ok(None),
    };
    Ok(Some(chat))
}

/// Клиент HTTP с таймаутами Koog.
fn http_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()?)
}

/// Адрес [base] и путь [path] через один `/` — `JavaKoogHttpClient.resolvePath`.
fn endpoint(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path)
}

/// POST тела [body] JSON на [url] с заголовками [headers]; ответ 2xx — разобранный JSON.
async fn post_json(
    http: &reqwest::Client,
    url: &str,
    headers: &[(&str, &str)],
    body: &Value,
) -> Result<Value, ModelError> {
    let mut request = http
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body.to_string());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = request.send().await.map_err(ModelError::Transport)?;
    let status = response.status();
    if !status.is_success() {
        return Err(ModelError::Status(status.as_u16()));
    }
    let text = response.text().await.map_err(ModelError::Transport)?;
    serde_json::from_str(&text).map_err(|err| ModelError::Decode(err.to_string()))
}

/// Ответ модели из частей [parts] с токенами [input]/[output]/[total] и причиной [finish_reason].
fn reply(
    parts: Vec<Part>,
    (input, output, total): (Option<i64>, Option<i64>, Option<i64>),
    finish_reason: Option<String>,
) -> Message {
    Message::Assistant {
        parts,
        meta: MetaInfo {
            total_tokens_count: total,
            input_tokens_count: input,
            output_tokens_count: output,
            ..MetaInfo::now()
        },
        finish_reason,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use axum::Router;
    use axum::body::Bytes;
    use axum::http::{HeaderMap, StatusCode, Uri};
    use axum::routing::any;

    use super::*;

    /// Запрос, принятый заглушкой провайдера.
    #[derive(Debug, Clone)]
    pub(crate) struct Seen {
        pub path: String,
        pub headers: HeaderMap,
        pub body: Value,
    }

    /// Заглушка API провайдера: [answer] по принятым запросам отдаёт статус и тело; возвращает адрес и журнал.
    pub(crate) async fn stub(
        answer: impl Fn(&[Seen]) -> (u16, String) + Send + Sync + 'static,
    ) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let answer = Arc::new(answer);
        let app = Router::new().fallback(any({
            let seen = seen.clone();
            move |uri: Uri, headers: HeaderMap, body: Bytes| async move {
                let (status, text) = {
                    let mut seen = seen.lock().unwrap();
                    seen.push(Seen {
                        path: uri.path().to_owned(),
                        headers,
                        body: serde_json::from_slice(&body).unwrap(),
                    });
                    answer(&seen)
                };
                (
                    StatusCode::from_u16(status).unwrap(),
                    [("content-type", "application/json")],
                    text,
                )
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{address}"), seen)
    }

    /// Заглушка, отдающая ответы [replies] по очереди со статусом 200.
    pub(crate) async fn replay(replies: Vec<String>) -> (String, Arc<Mutex<Vec<Seen>>>) {
        let queue = Mutex::new(VecDeque::from(replies));
        stub(move |_| (200, queue.lock().unwrap().pop_front().unwrap())).await
    }

    fn ai(provider: &str, model: &str, key: &str, base_url: &str) -> AiConfig {
        AiConfig {
            provider: provider.into(),
            model: model.into(),
            api_key: key.into(),
            base_url: base_url.into(),
        }
    }

    #[test]
    fn incomplete_or_unknown_configuration_is_unavailable() {
        for config in [
            ai("", "", "", ""),
            ai("", "model", "private-key", ""),
            ai("unknown", "model", "private-key", ""),
            ai("openai", "", "private-key", ""),
            ai("openai", "model", "", ""),
            ai("openai", "  ", "private-key", ""),
        ] {
            assert!(
                connect(&config, "assistant").unwrap().is_none(),
                "{config:?}"
            );
        }
        for provider in ["openai", " OpenAI ", "anthropic", "openrouter", "DEEPSEEK"] {
            assert!(
                connect(&ai(provider, "chosen-model", "test-key", ""), "assistant")
                    .unwrap()
                    .is_some(),
                "{provider}"
            );
        }
    }

    /// Провайдер `openai` с адресом из `AI_BASE_URL` ходит в `<адрес>/v1/chat/completions` — на стенде e2e
    /// это заглушка WireMock (`AI_BASE_URL=http://wiremock:8080`), та же, что у Kotlin.
    #[tokio::test]
    async fn openai_with_base_url_calls_compatible_api() {
        let (url, seen) = replay(vec![
            r#"{"id":"chatcmpl_1","object":"chat.completion","created":0,"model":"fake","choices":[{"index":0,"message":{"role":"assistant","content":"Готово"},"finish_reason":"stop"}]}"#.into(),
        ])
        .await;
        let model = connect(
            &ai("openai", " e2e ", "e2e", &format!("{url}/")),
            "assistant",
        )
        .unwrap()
        .unwrap();
        let answer = model
            .execute(ChatRequest {
                messages: &[Message::user(vec![Part::text("Привет")])],
                tools: &[],
                max_tokens: None,
                disable_thinking: false,
            })
            .await
            .unwrap();
        assert_eq!(answer.parts(), [Part::text("Готово")]);
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].path, "/v1/chat/completions");
        assert_eq!(seen[0].headers["authorization"], "Bearer e2e");
        assert_eq!(seen[0].body["model"], "e2e");
    }

    #[test]
    fn history_is_koog_json() {
        let parts = vec![
            Part::text("a"),
            Part::ToolCall {
                id: None,
                tool: "t".into(),
                args: "{}".into(),
            },
            Part::ToolResult {
                id: Some("c".into()),
                tool: "t".into(),
                parts: vec![Part::text("r")],
                is_error: true,
            },
        ];
        let message = Message::Assistant {
            parts,
            meta: MetaInfo {
                timestamp: "2026-12-07T01:13:34.762474Z".parse().unwrap(),
                total_tokens_count: Some(3),
                input_tokens_count: None,
                output_tokens_count: None,
            },
            finish_reason: None,
        };
        let json = serde_json::to_value(&message).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "type": "ai.koog.prompt.message.Message.Assistant",
                "parts": [
                    {"type": "ai.koog.prompt.message.MessagePart.Text", "text": "a"},
                    {"type": "ai.koog.prompt.message.MessagePart.Tool.Call", "tool": "t", "args": "{}"},
                    {"type": "ai.koog.prompt.message.MessagePart.Tool.Result", "id": "c", "tool": "t",
                     "parts": [{"type": "ai.koog.prompt.message.MessagePart.Text", "text": "r"}], "isError": true}
                ],
                "metaInfo": {"timestamp": "2026-12-07T01:13:34.762474Z", "totalTokensCount": 3}
            })
        );
        assert_eq!(serde_json::from_value::<Message>(json).unwrap(), message);
        let reasoning: Message = serde_json::from_value(serde_json::json!({
            "metaInfo": {"timestamp": "2026-12-07T01:13:34Z", "modelId": "m"},
            "parts": [{"type": "ai.koog.prompt.message.MessagePart.Reasoning", "content": ["…"]}],
            "rawResponse": null,
            "type": "ai.koog.prompt.message.Message.Assistant"
        }))
        .unwrap();
        assert_eq!(reasoning.parts(), [Part::Unsupported]);
        assert!(
            serde_json::to_string(&Message::user(vec![Part::Image {
                data: vec![1],
                mime_type: "image/png".into()
            }]))
            .is_err()
        );
    }
}
