//! OpenAI-совместимый Chat Completions — `OpenAILLMClient`, `OpenRouterLLMClient` и `DeepSeekLLMClient` Koog
//! (`AbstractOpenAILLMClient`) в объёме ассистента: текст, изображения, вызов инструментов, без потоковой выдачи.
//! Тело запроса — как у Koog (поля и порядок; проверено фикстурой `kotlin_llm.json`).

use athletica_core::values::kotlin_trim;
use base64ct::{Base64, Encoding};
use serde_json::{Map, Value, json};

use super::{
    ChatModel, ChatRequest, Message, ModelError, ModelFuture, Part, args_object, endpoint,
    http_client, post_json, reply,
};

/// Вариант OpenAI-совместимого API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// OpenAI или совместимый сервис по `AI_BASE_URL` (стенд e2e — WireMock); предел ответа —
    /// `max_completion_tokens`.
    OpenAi,
    /// OpenRouter; предел — `max_tokens`.
    OpenRouter,
    /// DeepSeek; предел — `max_tokens`, ход ассистента выключает рассуждения (`thinking`).
    DeepSeek,
}

impl Dialect {
    /// Адрес API по умолчанию — `XxxClientSettings` Koog.
    fn base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com",
            Self::OpenRouter => "https://openrouter.ai",
            Self::DeepSeek => "https://api.deepseek.com",
        }
    }

    /// Путь Chat Completions.
    fn path(self) -> &'static str {
        match self {
            Self::OpenAi => "v1/chat/completions",
            Self::OpenRouter => "api/v1/chat/completions",
            Self::DeepSeek => "chat/completions",
        }
    }
}

/// Модель OpenAI-совместимого API.
pub struct OpenAiModel {
    /// Клиент HTTP.
    http: reqwest::Client,
    /// Адрес Chat Completions.
    url: String,
    /// Заголовок `Authorization: Bearer <ключ>`.
    authorization: String,
    /// Идентификатор модели.
    model: String,
    /// Вариант API.
    dialect: Dialect,
}

impl OpenAiModel {
    /// Модель [model] варианта [dialect] по адресу [base_url] (иначе — адрес варианта) с ключом [api_key];
    /// запросов при создании не делает.
    pub fn new(
        dialect: Dialect,
        base_url: Option<&str>,
        api_key: &str,
        model: &str,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            http: http_client()?,
            url: endpoint(base_url.unwrap_or(dialect.base_url()), dialect.path()),
            authorization: format!("Bearer {api_key}"),
            model: model.to_owned(),
            dialect,
        })
    }

    /// Тело запроса [request] — `serializeProviderChatRequest` варианта.
    fn body(&self, request: &ChatRequest<'_>) -> Value {
        let mut body = Map::new();
        body.insert("messages".into(), Value::Array(messages(request.messages)));
        body.insert("model".into(), self.model.clone().into());
        let tools = (!request.tools.is_empty()).then(|| {
            Value::Array(
                request
                    .tools
                    .iter()
                    .map(|tool| {
                        json!({
                            "function": {
                                "name": tool.name,
                                "description": tool.description,
                                "parameters": tool.parameters,
                            },
                            "type": "function",
                        })
                    })
                    .collect(),
            )
        });
        let max_tokens = request.max_tokens.map(Value::from);
        if self.dialect == Dialect::OpenAi {
            if let Some(max) = max_tokens {
                body.insert("max_completion_tokens".into(), max);
            }
            body.insert("stream".into(), false.into());
            if let Some(tools) = tools {
                body.insert("tools".into(), tools);
            }
        } else {
            body.insert("stream".into(), false.into());
            if let Some(tools) = tools {
                body.insert("tools".into(), tools);
            }
            if let Some(max) = max_tokens {
                body.insert("max_tokens".into(), max);
            }
            if self.dialect == Dialect::DeepSeek && request.disable_thinking {
                body.insert("thinking".into(), json!({ "type": "disabled" }));
            }
        }
        Value::Object(body)
    }
}

impl ChatModel for OpenAiModel {
    fn execute<'a>(&'a self, request: ChatRequest<'a>) -> ModelFuture<'a> {
        Box::pin(async move {
            let body = self.body(&request);
            let response = post_json(
                &self.http,
                &self.url,
                &[("Authorization", &self.authorization)],
                &body,
            )
            .await?;
            parse(&response)
        })
    }
}

/// Сообщения [messages] в формате Chat Completions — `convertPromptToMessages` Koog: каждая часть инструкции —
/// своё `system`; результаты инструментов — сообщения `tool` перед текстом пользователя.
fn messages(messages: &[Message]) -> Vec<Value> {
    let mut out = Vec::new();
    for message in messages {
        match message {
            Message::System { parts, .. } => {
                parts.iter().for_each(|part| {
                    if let Part::Text { text } = part {
                        out.push(json!({ "role": "system", "content": text }));
                    }
                });
            }
            Message::User { parts, .. } => {
                parts.iter().for_each(|part| {
                    if let Part::ToolResult { id, parts, .. } = part {
                        out.push(json!({
                            "role": "tool",
                            "content": text_lines(parts),
                            "tool_call_id": id.clone().unwrap_or_else(random_id),
                        }));
                    }
                });
                if let Some(content) = content(parts) {
                    out.push(json!({ "role": "user", "content": content }));
                }
            }
            Message::Assistant { parts, .. } => {
                let mut assistant = Map::new();
                assistant.insert("role".into(), "assistant".into());
                if let Some(content) = content(parts) {
                    assistant.insert("content".into(), content);
                }
                let calls: Vec<Value> = parts
                    .iter()
                    .filter_map(|part| match part {
                        Part::ToolCall { id, tool, args } => Some(json!({
                            "id": id.clone().unwrap_or_else(random_id),
                            "function": { "name": tool, "arguments": args },
                            "type": "function",
                        })),
                        _ => None,
                    })
                    .collect();
                if !calls.is_empty() {
                    assistant.insert("tool_calls".into(), Value::Array(calls));
                }
                out.push(Value::Object(assistant));
            }
        }
    }
    out
}

/// Идентификатор вызова, которого не дал провайдер (`Uuid.random()` у Koog).
fn random_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Текстовые части [parts] через перевод строки — содержимое сообщения `tool`.
fn text_lines(parts: &[Part]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            Part::Text { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Содержимое из текста и изображений [parts]: один текст — строкой, иначе массивом частей; нет таких частей —
/// `None` (`toMessageContent` Koog).
fn content(parts: &[Part]) -> Option<Value> {
    let content: Vec<&Part> = parts
        .iter()
        .filter(|part| matches!(part, Part::Text { .. } | Part::Image { .. }))
        .collect();
    match content.as_slice() {
        [] => None,
        [Part::Text { text }] => Some(text.clone().into()),
        parts => Some(Value::Array(
            parts
                .iter()
                .filter_map(|part| match part {
                    Part::Text { text } => Some(json!({ "type": "text", "text": text })),
                    Part::Image { data, mime_type } => Some(json!({
                        "type": "image_url",
                        "image_url": {
                            "url": format!("data:{mime_type};base64,{}", Base64::encode_string(data)),
                        },
                    })),
                    _ => None,
                })
                .collect(),
        )),
    }
}

/// Ответ модели из первого варианта `choices` [response] — `toMessageResponse` Koog: непустой текст, затем вызовы
/// инструментов (пустые аргументы — `{}`, иначе JSON-объект, записанный заново без пробелов).
fn parse(response: &Value) -> Result<Message, ModelError> {
    let decode = |what: &str| ModelError::Decode(what.to_owned());
    let choice = response["choices"]
        .as_array()
        .and_then(|choices| choices.first())
        .ok_or_else(|| decode("empty choices"))?;
    let message = &choice["message"];
    let mut parts = Vec::new();
    let mut add_text = |text: &str| {
        if !kotlin_trim(text).is_empty() {
            parts.push(Part::text(text));
        }
    };
    match &message["content"] {
        Value::Null => {}
        Value::String(text) => add_text(text),
        Value::Array(items) => {
            for item in items {
                match (item["type"].as_str(), item["text"].as_str()) {
                    (Some("text"), Some(text)) => add_text(text),
                    _ => return Err(decode("unsupported content part")),
                }
            }
        }
        _ => return Err(decode("content")),
    }
    if let Some(calls) = message["tool_calls"].as_array() {
        for call in calls {
            let (Some(id), Some(tool)) = (call["id"].as_str(), call["function"]["name"].as_str())
            else {
                return Err(decode("tool call"));
            };
            let arguments = call["function"]["arguments"].as_str().unwrap_or_default();
            let args = if arguments.is_empty() {
                "{}".to_owned()
            } else {
                Value::Object(args_object(arguments).map_err(|_| decode("tool arguments"))?)
                    .to_string()
            };
            parts.push(Part::ToolCall {
                id: Some(id.to_owned()),
                tool: tool.to_owned(),
                args,
            });
        }
    }
    let usage = &response["usage"];
    Ok(reply(
        parts,
        (
            usage["prompt_tokens"].as_i64(),
            usage["completion_tokens"].as_i64(),
            usage["total_tokens"].as_i64(),
        ),
        choice["finish_reason"].as_str().map(str::to_owned),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::ToolDescriptor;
    use super::super::tests::{replay, stub};
    use super::*;

    fn request<'a>(messages: &'a [Message], tools: &'a [ToolDescriptor]) -> ChatRequest<'a> {
        ChatRequest {
            messages,
            tools,
            max_tokens: Some(2048),
            disable_thinking: true,
        }
    }

    #[tokio::test]
    async fn tool_calls_text_and_usage_are_parsed() {
        let (url, _) = replay(vec![
            r#"{"choices":[{"index":0,"message":{"role":"assistant","content":[{"type":"text","text":" "},{"type":"text","text":"Сейчас"}],"tool_calls":[{"id":"call_1","type":"function","function":{"name":"greet","arguments":"{ \"name\" : \"Иван\" }"}},{"id":"call_2","type":"function","function":{"name":"noop","arguments":""}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}"#.into(),
        ])
        .await;
        let model = OpenAiModel::new(Dialect::OpenRouter, Some(&url), "k", "m").unwrap();
        let answer = model.execute(request(&[], &[])).await.unwrap();
        let Message::Assistant {
            parts,
            meta,
            finish_reason,
        } = answer
        else {
            panic!("не ответ модели")
        };
        assert_eq!(
            parts,
            [
                Part::text("Сейчас"),
                Part::ToolCall {
                    id: Some("call_1".into()),
                    tool: "greet".into(),
                    args: r#"{"name":"Иван"}"#.into()
                },
                Part::ToolCall {
                    id: Some("call_2".into()),
                    tool: "noop".into(),
                    args: "{}".into()
                },
            ]
        );
        assert_eq!(
            (
                meta.input_tokens_count,
                meta.output_tokens_count,
                meta.total_tokens_count
            ),
            (Some(10), Some(5), Some(15))
        );
        assert_eq!(finish_reason.as_deref(), Some("tool_calls"));
    }

    #[tokio::test]
    async fn provider_failures_are_errors() {
        let (url, _) = stub(|seen| match seen.len() {
            1 => (500, r#"{"error":{"message":"overloaded"}}"#.into()),
            2 => (200, r#"{"error":{"message":"bad","code":400}}"#.into()),
            3 => (200, "not json".into()),
            _ => (
                200,
                r#"{"choices":[{"index":0,"message":{"role":"assistant","tool_calls":[{"id":"c","type":"function","function":{"name":"x","arguments":"[1]"}}]},"finish_reason":"tool_calls"}]}"#.into(),
            ),
        })
        .await;
        let model = OpenAiModel::new(Dialect::DeepSeek, Some(&url), "k", "m").unwrap();
        let mut kinds = Vec::new();
        for _ in 0..4 {
            kinds.push(model.execute(request(&[], &[])).await.unwrap_err().kind());
        }
        assert_eq!(kinds, ["status 500", "decode", "decode", "decode"]);
        let closed = crate::telegram::tests::closed_address().await;
        let model = OpenAiModel::new(Dialect::OpenAi, Some(&closed), "k", "m").unwrap();
        assert_eq!(
            model.execute(request(&[], &[])).await.unwrap_err().kind(),
            "transport"
        );
    }

    #[tokio::test]
    async fn image_is_a_data_url_part() {
        let (url, seen) = replay(vec![
            r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"{}"},"finish_reason":"stop"}]}"#.into(),
        ])
        .await;
        let model = OpenAiModel::new(Dialect::OpenAi, Some(&url), "k", "m").unwrap();
        let messages = [Message::user(vec![
            Part::text("Transcribe"),
            Part::Image {
                data: vec![1, 2, 3, 255],
                mime_type: "image/png".into(),
            },
        ])];
        model
            .execute(ChatRequest {
                messages: &messages,
                tools: &[],
                max_tokens: None,
                disable_thinking: false,
            })
            .await
            .unwrap();
        assert_eq!(
            seen.lock().unwrap()[0].body,
            json!({
                "messages": [{"role": "user", "content": [
                    {"type": "text", "text": "Transcribe"},
                    {"type": "image_url", "image_url": {"url": "data:image/png;base64,AQID/w=="}}
                ]}],
                "model": "m",
                "stream": false
            })
        );
    }
}
