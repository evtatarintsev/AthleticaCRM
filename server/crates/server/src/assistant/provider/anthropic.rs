//! Anthropic Messages — `AnthropicLLMClient` Koog в объёме ассистента: текст, изображения, вызов инструментов,
//! без потоковой выдачи и рассуждений. Тело запроса — как у Koog (проверено фикстурой `kotlin_llm.json`).

use base64ct::{Base64, Encoding};
use serde_json::{Value, json};

use super::{
    ChatModel, ChatRequest, Message, ModelError, ModelFuture, Part, args_object, endpoint,
    http_client, post_json, reply,
};

/// Адрес API — `AnthropicClientSettings` Koog; `AI_BASE_URL` к Anthropic, как в Kotlin, не применяется.
const BASE_URL: &str = "https://api.anthropic.com";
/// Путь Messages API.
const MESSAGES_PATH: &str = "v1/messages";
/// Версия API в заголовке `anthropic-version`.
const API_VERSION: &str = "2023-06-01";
/// Предел ответа, если запрос его не задал (`max_tokens` обязателен) — `MAX_TOKENS_DEFAULT` Koog.
const DEFAULT_MAX_TOKENS: u32 = 2048;

/// Модель Anthropic.
pub struct AnthropicModel {
    /// Клиент HTTP.
    http: reqwest::Client,
    /// Адрес Messages API.
    url: String,
    /// Ключ API (`x-api-key`).
    api_key: String,
    /// Идентификатор модели.
    model: String,
}

impl AnthropicModel {
    /// Модель [model] по адресу [base_url] (иначе — API Anthropic) с ключом [api_key]; запросов не делает.
    pub fn new(base_url: Option<&str>, api_key: &str, model: &str) -> anyhow::Result<Self> {
        Ok(Self {
            http: http_client()?,
            url: endpoint(base_url.unwrap_or(BASE_URL), MESSAGES_PATH),
            api_key: api_key.to_owned(),
            model: model.to_owned(),
        })
    }

    /// Тело запроса [request] — `createAnthropicRequest` Koog: инструкции — в `system`, `tools` и `system`
    /// передаются и пустыми.
    fn body(&self, request: &ChatRequest<'_>) -> Result<Value, ModelError> {
        let mut system = Vec::new();
        let mut messages = Vec::new();
        for message in request.messages {
            match message {
                Message::System { parts, .. } => parts.iter().for_each(|part| {
                    if let Part::Text { text } = part {
                        system.push(json!({ "text": text, "type": "text" }));
                    }
                }),
                Message::User { parts, .. } => {
                    messages.push(json!({ "role": "user", "content": blocks(parts)? }));
                }
                Message::Assistant { parts, .. } => {
                    messages.push(json!({ "role": "assistant", "content": blocks(parts)? }));
                }
            }
        }
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.parameters,
                })
            })
            .collect();
        Ok(json!({
            "model": self.model,
            "messages": messages,
            "max_tokens": request.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS),
            "stream": false,
            "system": system,
            "tools": tools,
        }))
    }
}

impl ChatModel for AnthropicModel {
    fn execute<'a>(&'a self, request: ChatRequest<'a>) -> ModelFuture<'a> {
        Box::pin(async move {
            let body = self.body(&request)?;
            let response = post_json(
                &self.http,
                &self.url,
                &[
                    ("x-api-key", &self.api_key),
                    ("anthropic-version", API_VERSION),
                ],
                &body,
            )
            .await?;
            parse(&response)
        })
    }
}

/// Блоки содержимого из частей [parts]; аргументы вызова — JSON-объект, иначе запрос не собирается.
fn blocks(parts: &[Part]) -> Result<Vec<Value>, ModelError> {
    let mut blocks = Vec::new();
    for part in parts {
        match part {
            Part::Text { text } => blocks.push(json!({ "type": "text", "text": text })),
            Part::Image { data, mime_type } => blocks.push(json!({
                "type": "image",
                "source": { "type": "base64", "data": Base64::encode_string(data), "media_type": mime_type },
            })),
            Part::ToolCall { id, tool, args } => {
                let input = args_object(args)
                    .map_err(|_| ModelError::Decode("tool call arguments".into()))?;
                blocks.push(json!({
                    "type": "tool_use",
                    "id": id.clone().unwrap_or_else(|| uuid::Uuid::now_v7().to_string()),
                    "name": tool,
                    "input": input,
                }));
            }
            Part::ToolResult {
                id,
                parts,
                is_error,
                ..
            } => {
                let content: Vec<Value> = parts
                    .iter()
                    .filter_map(|part| match part {
                        Part::Text { text } => Some(json!({ "type": "text", "text": text })),
                        _ => None,
                    })
                    .collect();
                blocks.push(json!({
                    "type": "tool_result",
                    "tool_use_id": id.clone().unwrap_or_default(),
                    "content": content,
                    "is_error": is_error,
                }));
            }
            Part::Unsupported => {}
        }
    }
    Ok(blocks)
}

/// Ответ модели из блоков [response] — `processAnthropicResponse` Koog: текст и вызовы по порядку; блок
/// рассуждений пропускается (рассуждения не включаются), прочие блоки — ошибка.
fn parse(response: &Value) -> Result<Message, ModelError> {
    let decode = |what: &str| ModelError::Decode(what.to_owned());
    let content = response["content"]
        .as_array()
        .ok_or_else(|| decode("content"))?;
    let mut parts = Vec::new();
    for block in content {
        match block["type"].as_str() {
            Some("text") => parts.push(Part::text(
                block["text"].as_str().ok_or_else(|| decode("text"))?,
            )),
            Some("tool_use") => {
                let (Some(id), Some(tool), Some(input)) = (
                    block["id"].as_str(),
                    block["name"].as_str(),
                    block["input"].as_object(),
                ) else {
                    return Err(decode("tool_use"));
                };
                parts.push(Part::ToolCall {
                    id: Some(id.to_owned()),
                    tool: tool.to_owned(),
                    args: Value::Object(input.clone()).to_string(),
                });
            }
            Some("thinking" | "redacted_thinking") => {}
            _ => return Err(decode("unsupported content block")),
        }
    }
    let usage = &response["usage"];
    let input = usage["input_tokens"].as_i64();
    let output = usage["output_tokens"].as_i64();
    let total = input.map(|input| input + output.unwrap_or(0)).or(output);
    Ok(reply(
        parts,
        (input, output, total),
        response["stop_reason"].as_str().map(str::to_owned),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{replay, stub};
    use super::*;

    #[tokio::test]
    async fn image_and_default_max_tokens() {
        let (url, seen) = replay(vec![
            r#"{"id":"msg_1","type":"message","role":"assistant","model":"m","content":[{"type":"thinking","thinking":"…","signature":"s"},{"type":"text","text":"{}"}],"stop_reason":"end_turn","usage":{"output_tokens":4}}"#.into(),
        ])
        .await;
        let model = AnthropicModel::new(Some(&url), "secret", "m").unwrap();
        let messages = [
            Message::system("Transcribe tables"),
            Message::user(vec![
                Part::text("Transcribe"),
                Part::Image {
                    data: vec![1, 2, 3, 255],
                    mime_type: "image/jpeg".into(),
                },
            ]),
        ];
        let answer = model
            .execute(ChatRequest {
                messages: &messages,
                tools: &[],
                max_tokens: None,
                disable_thinking: true,
            })
            .await
            .unwrap();
        let Message::Assistant {
            parts,
            meta,
            finish_reason,
        } = answer
        else {
            panic!("не ответ модели")
        };
        assert_eq!(parts, [Part::text("{}")]);
        assert_eq!(
            (meta.total_tokens_count, finish_reason.as_deref()),
            (Some(4), Some("end_turn"))
        );
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].path, "/v1/messages");
        assert_eq!(seen[0].headers["x-api-key"], "secret");
        assert_eq!(seen[0].headers["anthropic-version"], "2023-06-01");
        assert_eq!(
            seen[0].body,
            json!({
                "model": "m",
                "messages": [{"role": "user", "content": [
                    {"type": "text", "text": "Transcribe"},
                    {"type": "image", "source": {"type": "base64", "data": "AQID/w==", "media_type": "image/jpeg"}}
                ]}],
                "max_tokens": 2048,
                "stream": false,
                "system": [{"text": "Transcribe tables", "type": "text"}],
                "tools": []
            })
        );
    }

    #[tokio::test]
    async fn provider_failures_are_errors() {
        let (url, _) = stub(|seen| match seen.len() {
            1 => (529, r#"{"type":"error","error":{"type":"overloaded_error"}}"#.into()),
            2 => (200, r#"{"type":"error"}"#.into()),
            _ => (
                200,
                r#"{"content":[{"type":"server_tool_use","id":"x","name":"web_search","input":{}}]}"#.into(),
            ),
        })
        .await;
        let model = AnthropicModel::new(Some(&url), "k", "m").unwrap();
        let mut kinds = Vec::new();
        for _ in 0..3 {
            let request = ChatRequest {
                messages: &[],
                tools: &[],
                max_tokens: Some(10),
                disable_thinking: false,
            };
            kinds.push(model.execute(request).await.unwrap_err().kind());
        }
        assert_eq!(kinds, ["status 529", "decode", "decode"]);
        let broken = [Message::Assistant {
            parts: vec![Part::ToolCall {
                id: None,
                tool: "t".into(),
                args: "[]".into(),
            }],
            meta: super::super::MetaInfo::now(),
            finish_reason: None,
        }];
        let request = ChatRequest {
            messages: &broken,
            tools: &[],
            max_tokens: None,
            disable_thinking: false,
        };
        assert_eq!(model.execute(request).await.unwrap_err().kind(), "decode");
    }
}
