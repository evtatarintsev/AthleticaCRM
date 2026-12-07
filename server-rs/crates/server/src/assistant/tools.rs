//! Инструменты хода — `ToolRegistry` из `AssistantService.send` Kotlin. Имена, описания и JSON Schema аргументов
//! (`tools.json`) сняты с Koog (`tests/fixtures/kotlin_assistant_tools.json`, OpenAI-форма); та же схема уходит
//! и Anthropic. Каждый вызов с записью — своя короткая транзакция с перепроверкой доступа сотрудника.

use api::generated::models::{AssistantBlock, AssistantClientPayload, ClientContactInput};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, RawUuid, parse_uuid};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::imports::drafts;
use super::imports::rows::PrepareImportArgs;
use super::provider::ToolDescriptor;
use super::provider::runner::{ToolError, Tools, tool_args};
use super::{AssistantService, assistant_error, client_drafts};
use crate::assistant::client_drafts::PrepareClientArgs;

/// Имя инструмента чтения статьи справки: его вызовы не сохраняются в истории хода.
pub const HELP_ARTICLE: &str = "help_article";

/// Описания инструментов из `tools.json`.
pub fn descriptors() -> Result<Vec<ToolDescriptor>, serde_json::Error> {
    #[derive(Deserialize)]
    struct Stored {
        name: String,
        description: String,
        parameters: Value,
    }
    let stored: Vec<Stored> = serde_json::from_str(include_str!("tools.json"))?;
    Ok(stored
        .into_iter()
        .map(|it| ToolDescriptor {
            name: it.name,
            description: it.description,
            parameters: it.parameters,
        })
        .collect())
}

/// Аргументы `help_article`.
#[derive(Deserialize)]
struct HelpArticleArgs {
    /// Идентификатор статьи из оглавления.
    id: String,
}

/// Аргументы `save_client`: только ID ранее показанной карточки.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveClientArgs {
    /// ID клиента из `prepare_client`.
    client_id: String,
}

/// Аргументы `save_import`: только ID ранее показанной пакетной карточки.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveImportArgs {
    /// ID черновика из `prepare_import`.
    draft_id: String,
}

/// Инструменты хода [`TurnTools::message`] диалога [`TurnTools::dialog`]; показанные карточки и квитанции —
/// в [`TurnTools::blocks`].
pub struct TurnTools<'a> {
    /// Сервис ассистента.
    pub service: &'a AssistantService,
    /// Контекст запроса сотрудника.
    pub ctx: &'a EmployeeCtx,
    /// Диалог.
    pub dialog: RawUuid,
    /// Ход.
    pub message: RawUuid,
    /// Блоки ответа по порядку вызовов.
    pub blocks: Vec<AssistantBlock>,
}

impl Tools for TurnTools<'_> {
    fn descriptors(&self) -> &[ToolDescriptor] {
        &self.service.descriptors
    }

    async fn call(
        &mut self,
        name: &str,
        args: Map<String, Value>,
    ) -> Option<Result<String, ToolError>> {
        Some(match name {
            HELP_ARTICLE => self.help_article(args),
            "prepare_client" => self.prepare_client(args).await,
            "save_client" => self.save_client(args).await,
            "prepare_import" => self.prepare_import(args).await,
            "save_import" => self.save_import(args).await,
            _ => return None,
        })
    }
}

impl TurnTools<'_> {
    /// Статья справки на языке сотрудника; только чтение.
    fn help_article(&self, args: Map<String, Value>) -> Result<String, ToolError> {
        let args: HelpArticleArgs = tool_args(args)?;
        Ok(match self.service.help.article(self.ctx.lang, &args.id) {
            Some(article) => format!("# {}\n\n{}", article.title, article.markdown),
            None => json!({ "error": "HELP_ARTICLE_NOT_FOUND" }).to_string(),
        })
    }

    /// Карточка нового клиента; ошибка — `{"error": код, "field": сообщение}`, как у Kotlin.
    async fn prepare_client(&mut self, args: Map<String, Value>) -> Result<String, ToolError> {
        let args: PrepareClientArgs = tool_args(args)?;
        let (dialog, message) = (self.dialog, self.message);
        let prepared = self
            .service
            .in_access(self.ctx, |storage, tx| {
                Box::pin(client_drafts::prepare(storage, tx, dialog, message, args))
            })
            .await;
        match prepared {
            Ok(block) => {
                let mut result = serde_json::to_value(&block).map_err(internal)?;
                result["payload"] = without_defaults(&block.payload)?;
                self.blocks.push(AssistantBlock::ClientDraft(block));
                Ok(result.to_string())
            }
            Err(AppError::Internal(err)) => Err(ToolError::Failed(AppError::Internal(err))),
            Err(err) => {
                let field = match &err {
                    AppError::Domain { message, .. } => message.clone(),
                    other => other.to_string(),
                };
                Ok(json!({ "error": err.code(), "field": field }).to_string())
            }
        }
    }

    /// Создание клиента карточки после подтверждения в следующем обмене.
    async fn save_client(&mut self, args: Map<String, Value>) -> Result<String, ToolError> {
        let args: SaveClientArgs = tool_args(args)?;
        let client = ClientId::from(
            parse_uuid(&args.client_id).ok_or_else(|| assistant_error("VALIDATION"))?,
        );
        let (dialog, message) = (self.dialog, self.message);
        let created = self
            .service
            .in_access(self.ctx, |storage, tx| {
                Box::pin(client_drafts::save(
                    storage,
                    tx,
                    dialog,
                    client,
                    Some(message),
                ))
            })
            .await?;
        let result = serde_json::to_string(&created).map_err(internal)?;
        self.blocks.push(AssistantBlock::ClientCreated(created));
        Ok(result)
    }

    /// Пакетная карточка импорта и сводка для модели.
    async fn prepare_import(&mut self, args: Map<String, Value>) -> Result<String, ToolError> {
        let args: PrepareImportArgs = tool_args(args)?;
        let (dialog, message) = (self.dialog, self.message);
        let (block, summary) = self
            .service
            .in_access(self.ctx, |storage, tx| {
                Box::pin(drafts::prepare(storage, tx, dialog, message, args))
            })
            .await?;
        self.blocks.push(AssistantBlock::ImportDraft(block));
        Ok(summary)
    }

    /// Создание клиентов пакетной карточки после подтверждения в следующем обмене.
    async fn save_import(&mut self, args: Map<String, Value>) -> Result<String, ToolError> {
        let args: SaveImportArgs = tool_args(args)?;
        let draft =
            RawUuid::from(parse_uuid(&args.draft_id).ok_or_else(|| assistant_error("VALIDATION"))?);
        let (dialog, message) = (self.dialog, self.message);
        let completed = self
            .service
            .in_access(self.ctx, |storage, tx| {
                Box::pin(drafts::save(storage, tx, dialog, draft, Some(message)))
            })
            .await?;
        let result = serde_json::to_string(&completed).map_err(internal)?;
        self.blocks.push(AssistantBlock::ImportCompleted(completed));
        Ok(result)
    }
}

/// Сбой сериализации результата — сбой инструмента.
fn internal(err: serde_json::Error) -> ToolError {
    ToolError::Failed(AppError::Internal(err.into()))
}

/// Карточка [payload] без значений по умолчанию — как `Json.encodeToString` Kotlin: без пустых даты рождения,
/// списков и подписей, у контактов — без пустой подписи и `isPrimary: false`.
fn without_defaults(payload: &AssistantClientPayload) -> Result<Value, ToolError> {
    let contact = |it: &ClientContactInput| -> Result<Value, ToolError> {
        let mut value = serde_json::to_value(it).map_err(internal)?;
        if let Some(object) = value.as_object_mut() {
            object.retain(|key, value| {
                !(key == "label" && value.is_null() || key == "isPrimary" && *value == false)
            });
        }
        Ok(value)
    };
    let mut value = serde_json::to_value(payload).map_err(internal)?;
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "contacts".into(),
            Value::Array(
                payload
                    .contacts
                    .iter()
                    .map(contact)
                    .collect::<Result<_, _>>()?,
            ),
        );
        object.retain(|_, value| match value {
            Value::Null => false,
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            _ => true,
        });
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::{ContactType, Gender};
    use indexmap::IndexMap;

    use super::*;

    /// Описания совпадают с инструментами Koog (OpenAI-форма фикстуры).
    #[test]
    fn descriptors_match_kotlin() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/kotlin_assistant_tools.json"
        ))
        .unwrap();
        let ours: Vec<Value> = descriptors()
            .unwrap()
            .into_iter()
            .map(|it| {
                json!({
                    "function": { "name": it.name, "description": it.description, "parameters": it.parameters },
                    "type": "function",
                })
            })
            .collect();
        assert_eq!(Value::Array(ours), fixture["openai"]);
    }

    #[test]
    fn card_result_omits_defaults() {
        let payload = AssistantClientPayload {
            name: "Иван".into(),
            gender: Gender::Male,
            birthday: None,
            contacts: vec![ClientContactInput {
                r#type: ContactType::Phone,
                value: "89091302211".into(),
                label: None,
                is_primary: true,
            }],
            custom_fields: Vec::new(),
            custom_field_labels: IndexMap::new(),
        };
        assert_eq!(
            without_defaults(&payload).unwrap().to_string(),
            r#"{"name":"Иван","gender":"MALE","contacts":[{"type":"PHONE","value":"89091302211","isPrimary":true}]}"#
        );
    }
}
