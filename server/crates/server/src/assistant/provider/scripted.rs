//! Сценарная модель для тестов — то же, что `stubLlm` стенда e2e (`e2e/support/providers.ts`) и `FakeAssistant`
//! Kotlin: ответы (текст или вызовы инструментов) по очереди, последний повторяется, как сценарий WireMock в
//! последнем состоянии; без ответов — «Ответ заглушки», как стаб по умолчанию (`stand/wiremock/mappings/llm.json`).

use std::sync::Mutex;

use serde_json::Value;

use super::{ChatModel, ChatRequest, Message, ModelError, ModelFuture, Part, reply};

/// Ход сценарной модели.
#[derive(Debug, Clone)]
pub(crate) enum Reply {
    /// Текстовый ответ.
    Text(String),
    /// Вызовы инструментов `(имя, аргументы)` одним ответом.
    Calls(Vec<(String, Value)>),
    /// Провайдер отвечает статусом.
    Fail(u16),
}

/// Текстовый ход.
pub(crate) fn text(text: &str) -> Reply {
    Reply::Text(text.into())
}

/// Ход с одним вызовом [tool] с аргументами [args].
pub(crate) fn call(tool: &str, args: Value) -> Reply {
    Reply::Calls(vec![(tool.into(), args)])
}

/// Сценарная модель: принятые запросы — в [`ScriptedModel::requests`].
#[derive(Debug, Default)]
pub(crate) struct ScriptedModel {
    /// Ходы по порядку.
    replies: Vec<Reply>,
    /// Сообщения и имена инструментов каждого запроса.
    pub requests: Mutex<Vec<(Vec<Message>, Vec<String>)>>,
}

impl ScriptedModel {
    /// Модель с ходами [replies].
    pub(crate) fn new(replies: Vec<Reply>) -> Self {
        Self {
            replies,
            requests: Mutex::default(),
        }
    }

    /// Число запросов к модели.
    pub(crate) fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

impl ChatModel for ScriptedModel {
    fn execute<'a>(&'a self, request: ChatRequest<'a>) -> ModelFuture<'a> {
        let index = {
            let mut requests = self.requests.lock().unwrap();
            requests.push((
                request.messages.to_vec(),
                request.tools.iter().map(|tool| tool.name.clone()).collect(),
            ));
            requests.len() - 1
        };
        let step = index.min(self.replies.len().saturating_sub(1));
        let result = match self.replies.get(step) {
            None => Ok(reply(
                vec![Part::text("Ответ заглушки")],
                (None, None, None),
                None,
            )),
            Some(Reply::Text(text)) => Ok(reply(
                vec![Part::text(text.clone())],
                (None, None, None),
                Some("stop".into()),
            )),
            Some(Reply::Calls(calls)) => Ok(reply(
                calls
                    .iter()
                    .enumerate()
                    .map(|(n, (tool, args))| Part::ToolCall {
                        id: Some(format!("call_{index}_{n}")),
                        tool: tool.clone(),
                        args: args.to_string(),
                    })
                    .collect(),
                (None, None, None),
                Some("tool_calls".into()),
            )),
            Some(Reply::Fail(status)) => Err(ModelError::Status(*status)),
        };
        Box::pin(std::future::ready(result))
    }
}
