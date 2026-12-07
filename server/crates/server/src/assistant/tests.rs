//! DB-тесты ассистента на сценарной модели — по смыслу `AssistantServiceTest`, `AssistantGuardTest`,
//! `AssistantStorageTest`, `AssistantImportTest` и `AssistantRoutesTest` Kotlin. Обращений к настоящей модели нет.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use api::generated::models::{
    AssistantBlock, AssistantDialogResponse, AssistantDraftStatus, AssistantMessageStatus,
    AssistantSendRequest, AssistantSettingsRequest,
};
use athletica_core::auth::{EmployeeActor, EmployeeCtx};
use athletica_core::clock::{Clock, TestClock};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, EmployeeId, RawUuid, UploadId, UserId};
use athletica_core::lang::Lang;
use athletica_core::testing::TestDb;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use domain::storage::{FileStorage, StorageFuture};
use jiff::SignedDuration;
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use super::imports::recognizer::PhotoRecognizer;
use super::imports::recognizer::tests::ImageModel;
use super::provider::scripted::{Reply, ScriptedModel, call, text};
use super::provider::{ChatModel, ChatRequest, Message, MetaInfo, ModelFuture, Part};
use super::storage::AssistantStorage;
use super::*;
use crate::config::Config;
use crate::state::AppState;

/// Хранилище файлов в памяти.
#[derive(Default)]
struct MemoryFiles(Mutex<HashMap<String, Vec<u8>>>);

impl FileStorage for MemoryFiles {
    fn ensure_bucket(&self) -> StorageFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn put_object<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        _: &'a str,
        _: Option<&'a str>,
    ) -> StorageFuture<'a, ()> {
        self.0.lock().unwrap().insert(key.into(), bytes);
        Box::pin(async { Ok(()) })
    }

    fn get_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, Vec<u8>> {
        let bytes = self.0.lock().unwrap().get(key).cloned();
        Box::pin(async move {
            bytes.ok_or_else(|| AppError::Internal(anyhow::anyhow!("нет объекта {key}")))
        })
    }

    fn delete_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, ()> {
        self.0.lock().unwrap().remove(key);
        Box::pin(async { Ok(()) })
    }

    fn presigned_get_url<'a>(&'a self, key: &'a str) -> StorageFuture<'a, String> {
        Box::pin(async move { Ok(format!("memory://{key}")) })
    }
}

/// Модель, отвечающая функцией от сообщений запроса; запросы — в [`FnModel::requests`].
struct FnModel<F> {
    /// Ответ по сообщениям запроса.
    answer: F,
    /// Сообщения каждого запроса.
    requests: Mutex<Vec<Vec<Message>>>,
}

impl<F: Fn(&[Message]) -> Vec<Part> + Send + Sync> FnModel<F> {
    fn new(answer: F) -> Self {
        Self {
            answer,
            requests: Mutex::default(),
        }
    }
}

impl<F: Fn(&[Message]) -> Vec<Part> + Send + Sync> ChatModel for FnModel<F> {
    fn execute<'a>(&'a self, request: ChatRequest<'a>) -> ModelFuture<'a> {
        self.requests
            .lock()
            .unwrap()
            .push(request.messages.to_vec());
        let parts = (self.answer)(request.messages);
        Box::pin(std::future::ready(Ok(Message::Assistant {
            parts,
            meta: MetaInfo::now(),
            finish_reason: None,
        })))
    }
}

/// Вызов [tool] с аргументами [args].
fn tool_call(tool: &str, args: Value) -> Vec<Part> {
    vec![Part::ToolCall {
        id: Some(format!("call_{tool}")),
        tool: tool.into(),
        args: args.to_string(),
    }]
}

/// Число запросов в ходе: сообщения после последнего сообщения пользователя с текстом.
fn tool_rounds(messages: &[Message]) -> usize {
    messages
        .iter()
        .rev()
        .take_while(|it| !matches!(it, Message::User { parts, .. } if parts.iter().any(|p| matches!(p, Part::Text { .. }))))
        .filter(|it| matches!(it, Message::Assistant { .. }))
        .count()
}

/// Результат последнего инструмента в сообщениях [messages]: модель получает его строкой JSON, как от Koog.
fn last_result(messages: &[Message]) -> String {
    let raw = messages
        .iter()
        .rev()
        .flat_map(Message::parts)
        .find_map(|part| match part {
            Part::ToolResult { parts, .. } => Some(provider::output(parts)),
            _ => None,
        })
        .unwrap_or_default();
    serde_json::from_str(&raw).unwrap_or(raw)
}

/// UUID после ключа [key] в тексте [text] — как `SOURCE_ID` сценария e2e: до 8 небуквенно-цифровых знаков между
/// ключом и UUID.
fn uuid_after(text: &str, key: &str) -> Option<String> {
    let text = text.replace('\\', "");
    text.match_indices(key).find_map(|(at, _)| {
        let rest = &text[at + key.len()..];
        let skip = rest.find(|c: char| c.is_ascii_hexdigit())?;
        let candidate = rest.get(skip..skip + 36)?;
        (skip <= 8 && athletica_core::ids::parse_uuid(candidate).is_some())
            .then(|| candidate.to_owned())
    })
}

/// Организация с владельцем в базе и включённым ассистентом.
struct Fixture {
    db: TestDb,
    owner: EmployeeCtx,
    clock: Arc<TestClock>,
    files: Arc<MemoryFiles>,
}

impl Fixture {
    async fn new() -> Self {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let owner = EmployeeCtx {
            employee: EmployeeActor {
                is_owner: true,
                ..ctx.employee.clone()
            },
            ..ctx
        };
        db.insert_employee(&owner).await.unwrap();
        sqlx::query(
            "INSERT INTO assistant_settings(org_id, enabled, daily_message_limit) VALUES ($1, true, 100)",
        )
        .bind(owner.org_id)
        .execute(&db.pool)
        .await
        .unwrap();
        Self {
            db,
            owner,
            clock: Arc::new(TestClock::new()),
            files: Arc::default(),
        }
    }

    fn service(&self, model: Option<Arc<dyn ChatModel>>) -> Arc<AssistantService> {
        self.service_with(model, None)
    }

    fn service_with(
        &self,
        model: Option<Arc<dyn ChatModel>>,
        recognizer: Option<PhotoRecognizer>,
    ) -> Arc<AssistantService> {
        Arc::new(
            AssistantService::new(
                self.db.pool.clone(),
                self.clock.clone(),
                model,
                recognizer,
                self.files.clone(),
            )
            .unwrap(),
        )
    }

    /// Сотрудник организации владельца с логином; [granted] — персонально выданное право ассистента.
    async fn colleague(&self, granted: bool) -> EmployeeCtx {
        let ctx = EmployeeCtx {
            user_id: UserId::generate(),
            employee: EmployeeActor {
                id: EmployeeId::generate(),
                ..self.owner.employee.clone()
            },
            ..self.owner.clone()
        };
        let ctx = EmployeeCtx {
            employee: EmployeeActor {
                is_owner: false,
                ..ctx.employee
            },
            ..ctx
        };
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(ctx.user_id)
            .bind(ctx.user_id.to_string())
            .execute(&self.db.pool)
            .await
            .unwrap();
        self.db.insert_employee(&ctx).await.unwrap();
        if granted {
            self.grant(&ctx, true).await;
        }
        ctx
    }

    /// Выдаёт ([granted]) или отзывает право ассистента сотруднику [ctx].
    async fn grant(&self, ctx: &EmployeeCtx, granted: bool) {
        sqlx::query(
            "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
             VALUES ($1, 'CAN_USE_ASSISTANT', $2)
             ON CONFLICT (employee_id, permission_key) DO UPDATE SET is_granted = $2",
        )
        .bind(ctx.employee.id)
        .bind(granted)
        .execute(&self.db.pool)
        .await
        .unwrap();
    }

    /// Загрузка сотрудника [ctx] с содержимым [bytes].
    async fn upload(&self, ctx: &EmployeeCtx, name: &str, bytes: Vec<u8>) -> UploadId {
        let id = UploadId::generate();
        let key = format!("uploads/{id}");
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, $4, $5, 'application/octet-stream', $6)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(ctx.user_id)
        .bind(&key)
        .bind(name)
        .bind(i64::try_from(bytes.len()).unwrap())
        .execute(&self.db.pool)
        .await
        .unwrap();
        self.files.0.lock().unwrap().insert(key, bytes);
        id
    }

    async fn clients(&self) -> Vec<(ClientId, String)> {
        sqlx::query_as("SELECT id, name FROM clients WHERE org_id = $1 ORDER BY name")
            .bind(self.owner.org_id)
            .fetch_all(&self.db.pool)
            .await
            .unwrap()
    }
}

/// Сообщение [text] с вложениями [attachments] в диалог [dialog].
fn message(dialog: RawUuid, text: &str, attachments: Vec<UploadId>) -> AssistantSendRequest {
    AssistantSendRequest {
        dialog_id: dialog,
        text: text.into(),
        attachments,
    }
}

/// Последнее сообщение диалога.
fn last(dialog: &AssistantDialogResponse) -> &api::generated::models::AssistantMessage {
    dialog.messages.last().unwrap()
}

fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
    result.unwrap_err().code().to_owned()
}

#[tokio::test]
async fn settings_status_and_owner_rights() {
    let f = Fixture::new().await;
    sqlx::query("DELETE FROM assistant_settings")
        .execute(&f.db.pool)
        .await
        .unwrap();
    let offline = f.service(None);
    let status = offline.status(&f.owner).await.unwrap();
    assert!(!status.available && !status.enabled && status.permitted);
    let defaults = offline.settings(&f.owner).await.unwrap();
    assert_eq!(
        (
            defaults.enabled,
            defaults.daily_message_limit,
            defaults.accepted_messages
        ),
        (false, 100, 0)
    );
    let enable = |limit| AssistantSettingsRequest {
        enabled: true,
        daily_message_limit: limit,
    };
    assert_eq!(
        code(offline.update_settings(&f.owner, enable(20)).await),
        "ASSISTANT_UNAVAILABLE"
    );

    let service = f.service(Some(Arc::new(ScriptedModel::new(vec![]))));
    assert_eq!(
        code(service.update_settings(&f.owner, enable(0)).await),
        "ASSISTANT_VALIDATION"
    );
    assert_eq!(code(service.current(&f.owner).await), "ASSISTANT_DISABLED");
    let updated = service.update_settings(&f.owner, enable(20)).await.unwrap();
    assert!(updated.available && updated.enabled);
    assert_eq!(updated.daily_message_limit, 20);

    let colleague = f.colleague(true).await;
    assert_eq!(
        code(service.settings(&colleague).await),
        "ASSISTANT_FORBIDDEN"
    );
    assert!(service.current(&colleague).await.is_ok());
    let stranger = f.colleague(false).await;
    assert!(!service.status(&stranger).await.unwrap().permitted);
    assert_eq!(
        code(service.current(&stranger).await),
        "ASSISTANT_FORBIDDEN"
    );

    sqlx::query("UPDATE employees SET blocked_at = now() WHERE id = $1")
        .bind(f.owner.employee.id)
        .execute(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(
        code(service.settings(&f.owner).await),
        "ASSISTANT_FORBIDDEN"
    );
    assert_eq!(code(service.current(&f.owner).await), "ASSISTANT_FORBIDDEN");
}

#[tokio::test]
async fn client_card_is_prepared_corrected_and_confirmed_later() {
    let f = Fixture::new().await;
    sqlx::query(
        "INSERT INTO custom_field_definitions
             (org_id, entity_type, field_key, label, field_type, config, is_required, is_searchable, is_sortable, display_order)
         VALUES ($1, 'CLIENT', 'school', 'Школа', 'text'::custom_field_type, '{}'::jsonb, true, false, false, 0)",
    )
    .bind(f.owner.org_id)
    .execute(&f.db.pool)
    .await
    .unwrap();
    let card = json!({
        "name": "Иванов Иван",
        "gender": "MALE",
        "birthday": "2012-05-04",
        "contacts": [{"type": "PHONE", "value": " 8 909 130-22-11 ", "label": "мама"}],
        "customFields": {"school": "№ 5"}
    });
    let missing = json!({"name": "Иванов Иван", "gender": "MALE"});
    let model = Arc::new(FnModel::new(move |messages: &[Message]| {
        let input = serde_json::to_string(messages).unwrap();
        match tool_rounds(messages) {
            0 if input.contains("Сохрани") => {
                let id = uuid_after(&input, "clientId").unwrap();
                tool_call("save_client", json!({ "clientId": id }))
            }
            0 => tool_call("prepare_client", missing.clone()),
            1 if !input.contains("Сохрани") => tool_call("prepare_client", card.clone()),
            2 => {
                let id = uuid_after(&last_result(messages), "clientId").unwrap();
                tool_call("save_client", json!({ "clientId": id }))
            }
            _ => vec![Part::text(last_result(messages))],
        }
    }));
    let service = f.service(Some(model.clone()));
    let dialog = service.create(&f.owner).await.unwrap();
    let answered = service
        .clone()
        .send(
            f.owner.clone(),
            message(dialog.id, "Добавь Иванова", vec![]),
        )
        .await
        .unwrap();
    let requests = model.requests.lock().unwrap().clone();
    assert_eq!(
        last_result(&requests[1]),
        r#"{"error":"ASSISTANT_FIELD_REQUIRED","field":"Школа (school)"}"#
    );
    assert_eq!(
        last(&answered).text,
        r#"{"error":"ASSISTANT_CONFIRMATION_REQUIRED"}"#,
        "сохранить карточку в том же обмене нельзя"
    );
    let AssistantBlock::ClientDraft(draft) = &last(&answered).blocks[0] else {
        panic!("нет карточки: {:?}", last(&answered).blocks);
    };
    assert_eq!(draft.status, AssistantDraftStatus::Pending);
    assert_eq!(draft.payload.name, "Иванов Иван");
    assert_eq!(draft.payload.contacts[0].value, "8 909 130-22-11");
    assert!(draft.payload.contacts[0].is_primary);
    assert_eq!(draft.payload.custom_field_labels["school"], "Школа");
    assert!(f.clients().await.is_empty());

    let saved = service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Сохрани", vec![]))
        .await
        .unwrap();
    assert!(matches!(
        last(&saved).blocks.as_slice(),
        [AssistantBlock::ClientCreated(created)] if created.client_id == draft.client_id
    ));
    assert_eq!(f.clients().await, [(draft.client_id, "Иванов Иван".into())]);
    let contacts: Vec<(String, Option<String>, bool)> =
        sqlx::query_as("SELECT value, label, is_primary FROM client_contacts WHERE client_id = $1")
            .bind(draft.client_id)
            .fetch_all(&f.db.pool)
            .await
            .unwrap();
    assert_eq!(
        contacts,
        [("8 909 130-22-11".into(), Some("мама".into()), true)]
    );
    assert_eq!(
        service.confirm(&f.owner, draft.client_id).await.unwrap(),
        draft.client_id
    );
    let current = service.current(&f.owner).await.unwrap();
    assert!(matches!(
        &current.messages[1].blocks[0],
        AssistantBlock::ClientDraft(card) if card.status == AssistantDraftStatus::Executed
    ));
    assert_eq!(f.clients().await.len(), 1);
}

/// Число доп. поля — конечное, пробелы по краям допустимы (`toDoubleOrNull`): NaN не попадает в JSON карточки.
#[tokio::test]
async fn card_number_field_must_be_finite() {
    let f = Fixture::new().await;
    sqlx::query(
        "INSERT INTO custom_field_definitions
             (org_id, entity_type, field_key, label, field_type, config, is_required, is_searchable, is_sortable, display_order)
         VALUES ($1, 'CLIENT', 'weight', 'Вес', 'number'::custom_field_type, '{}'::jsonb, false, false, false, 0)",
    )
    .bind(f.owner.org_id)
    .execute(&f.db.pool)
    .await
    .unwrap();
    for (raw, expected) in [
        ("NaN", Some("ASSISTANT_VALIDATION")),
        ("inf", Some("ASSISTANT_VALIDATION")),
        (" 31.5 ", None),
    ] {
        let model = Arc::new(FnModel::new(move |messages: &[Message]| {
            if tool_rounds(messages) == 0 {
                tool_call(
                    "prepare_client",
                    json!({"name": "Иванов Иван", "gender": "MALE", "customFields": {"weight": raw}}),
                )
            } else {
                vec![Part::text(last_result(messages))]
            }
        }));
        let service = f.service(Some(model));
        let dialog = service.create(&f.owner).await.unwrap();
        let answered = service
            .clone()
            .send(f.owner.clone(), message(dialog.id, "Добавь", vec![]))
            .await
            .unwrap();
        let result: Value = serde_json::from_str(&last(&answered).text).unwrap();
        assert_eq!(result["error"].as_str(), expected, "{raw}");
    }
}

#[tokio::test]
async fn direct_confirm_waits_for_turn_and_rechecks_access() {
    let f = Fixture::new().await;
    let colleague = f.colleague(true).await;
    let service = f.service(Some(Arc::new(ScriptedModel::new(vec![
        call(
            "prepare_client",
            json!({"name": "Петров Пётр", "gender": "MALE"}),
        ),
        text("Карточка готова"),
    ]))));
    let dialog = service.create(&colleague).await.unwrap();
    let answered = service
        .clone()
        .send(
            colleague.clone(),
            message(dialog.id, "Добавь Петрова", vec![]),
        )
        .await
        .unwrap();
    let AssistantBlock::ClientDraft(draft) = &last(&answered).blocks[0] else {
        panic!("нет карточки");
    };
    let storage = AssistantStorage {
        ctx: &colleague,
        now: f.clock.now(),
    };
    let mut tx = f.db.pool.begin().await.unwrap();
    storage
        .accept(&mut tx, dialog.id, "ещё", true, &[], storage::TURN_DEADLINE)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        code(service.confirm(&colleague, draft.client_id).await),
        "ASSISTANT_BUSY"
    );
    assert_eq!(
        code(service.confirm(&f.owner, draft.client_id).await),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
    f.clock
        .set(f.clock.now() + SignedDuration::from_secs(46))
        .unwrap();
    f.grant(&colleague, false).await;
    assert_eq!(
        code(service.confirm(&colleague, draft.client_id).await),
        "ASSISTANT_FORBIDDEN"
    );
    f.grant(&colleague, true).await;
    assert_eq!(
        service.confirm(&colleague, draft.client_id).await.unwrap(),
        draft.client_id,
        "просроченный ход не держит диалог, карточка завершённого хода подтверждается"
    );
}

#[tokio::test]
async fn expired_turn_fails_and_late_answer_is_dropped() {
    let f = Fixture::new().await;
    let clock = f.clock.clone();
    let model = Arc::new(FnModel::new(move |messages: &[Message]| {
        if tool_rounds(messages) == 0 {
            tool_call(
                "prepare_client",
                json!({"name": "Сидоров", "gender": "MALE"}),
            )
        } else {
            clock
                .set(clock.now() + SignedDuration::from_secs(60))
                .unwrap();
            vec![Part::text("поздно")]
        }
    }));
    let service = f.service(Some(model));
    let dialog = service.create(&f.owner).await.unwrap();
    let answered = service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Добавь", vec![]))
        .await
        .unwrap();
    let turn = last(&answered);
    assert_eq!(turn.status, AssistantMessageStatus::Failed);
    assert_eq!(turn.error_code.as_deref(), Some("ASSISTANT_TIMEOUT"));
    assert_eq!(turn.text, "");
    let status: String = sqlx::query_scalar("SELECT status FROM assistant_client_drafts")
        .fetch_one(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(status, "superseded");
}

#[tokio::test]
async fn provider_failure_spends_quota_and_limit_rejects() {
    let f = Fixture::new().await;
    sqlx::query("UPDATE assistant_settings SET daily_message_limit = 1")
        .execute(&f.db.pool)
        .await
        .unwrap();
    let service = f.service(Some(Arc::new(ScriptedModel::new(vec![Reply::Fail(500)]))));
    let dialog = service.create(&f.owner).await.unwrap();
    assert_eq!(
        code(
            service
                .clone()
                .send(f.owner.clone(), message(dialog.id, "  ", vec![]))
                .await
        ),
        "ASSISTANT_VALIDATION"
    );
    let failed = service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Привет", vec![]))
        .await
        .unwrap();
    assert_eq!(
        last(&failed).error_code.as_deref(),
        Some("ASSISTANT_PROVIDER_FAILURE")
    );
    assert_eq!(
        service.settings(&f.owner).await.unwrap().accepted_messages,
        1
    );
    assert_eq!(
        code(
            service
                .clone()
                .send(f.owner.clone(), message(dialog.id, "Ещё", vec![]))
                .await
        ),
        "ASSISTANT_LIMIT"
    );
    let unknown = f.service(Some(Arc::new(ScriptedModel::new(vec![
        call("delete_everything", json!({})),
        text("Не могу"),
    ]))));
    sqlx::query("UPDATE assistant_settings SET daily_message_limit = 5")
        .execute(&f.db.pool)
        .await
        .unwrap();
    let answered = unknown
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Удали всё", vec![]))
        .await
        .unwrap();
    assert_eq!(last(&answered).text, "Не могу");
    let steps = f.service(Some(Arc::new(ScriptedModel::new(vec![call(
        "help_article",
        json!({"id": "нет"}),
    )]))));
    let looped = steps
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Помоги", vec![]))
        .await
        .unwrap();
    assert_eq!(
        last(&looped).error_code.as_deref(),
        Some("ASSISTANT_PROVIDER_FAILURE")
    );
}

#[tokio::test]
async fn foreign_dialogs_cards_and_uploads_are_unavailable() {
    let f = Fixture::new().await;
    let service = f.service(Some(Arc::new(ScriptedModel::new(vec![
        call("prepare_client", json!({"name": "Орлов", "gender": "MALE"})),
        text("Готово"),
    ]))));
    let dialog = service.create(&f.owner).await.unwrap();
    let answered = service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Добавь", vec![]))
        .await
        .unwrap();
    let AssistantBlock::ClientDraft(draft) = &last(&answered).blocks[0] else {
        panic!("нет карточки");
    };

    let colleague = f.colleague(true).await;
    assert_eq!(
        code(
            service
                .clone()
                .send(colleague.clone(), message(dialog.id, "Чужое", vec![]))
                .await
        ),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
    assert_eq!(
        code(service.confirm(&colleague, draft.client_id).await),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
    let upload = f
        .upload(&f.owner, "клиенты.csv", "ФИО\nИван\n".into())
        .await;
    let own = service.create(&colleague).await.unwrap();
    assert_eq!(
        code(
            service
                .clone()
                .send(colleague.clone(), message(own.id, "", vec![upload]))
                .await
        ),
        "ASSISTANT_IMPORT_FILE_UNAVAILABLE"
    );

    let other = TestDb::ctx(&f.db).await.unwrap();
    let other = EmployeeCtx {
        employee: EmployeeActor {
            is_owner: true,
            ..other.employee
        },
        ..other
    };
    f.db.insert_employee(&other).await.unwrap();
    sqlx::query("INSERT INTO assistant_settings(org_id, enabled) VALUES ($1, true)")
        .bind(other.org_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(
        code(
            service
                .clone()
                .send(other.clone(), message(dialog.id, "Чужое", vec![]))
                .await
        ),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
    assert_eq!(
        code(service.confirm(&other, draft.client_id).await),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
    assert_eq!(service.current(&f.owner).await.unwrap().messages.len(), 2);
    let used: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(accepted_messages), 0) FROM assistant_usage")
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
    assert_eq!(used, 1);
}

#[tokio::test]
async fn table_import_prepares_card_and_creates_ready_rows() {
    let f = Fixture::new().await;
    let existing = ClientId::generate();
    sqlx::query(
        "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Старый Клиент', 'MALE')",
    )
    .bind(existing)
    .bind(f.owner.org_id)
    .execute(&f.db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO client_contacts (id, org_id, client_id, type, value, is_primary, position)
         VALUES (uuidv7(), $1, $2, 'PHONE', '+7 909 130-22-11', true, 0)",
    )
    .bind(f.owner.org_id)
    .bind(existing)
    .execute(&f.db.pool)
    .await
    .unwrap();
    let other = f.db.ctx().await.unwrap();
    let foreign = ClientId::generate();
    sqlx::query(
        "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Петров Пётр', 'MALE')",
    )
    .bind(foreign)
    .bind(other.org_id)
    .execute(&f.db.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO client_contacts (id, org_id, client_id, type, value, is_primary, position)
         VALUES (uuidv7(), $1, $2, 'PHONE', '89091302212', true, 0)",
    )
    .bind(other.org_id)
    .bind(foreign)
    .execute(&f.db.pool)
    .await
    .unwrap();
    let csv = "ФИО;Телефон;Пол\nИванова Мария;89091302212;ж\nСтарый Двойник;89091302211;м\n;;м\nПетров Пётр;89091302213;м\n";
    let model = Arc::new(FnModel::new(|messages: &[Message]| {
        let input = serde_json::to_string(messages).unwrap();
        if tool_rounds(messages) == 0 {
            let source = uuid_after(&input, "sourceId").unwrap();
            tool_call(
                "prepare_import",
                json!({
                    "sourceId": source,
                    "headerRow": 1,
                    "columns": [
                        {"index": 0, "target": "name"},
                        {"index": 1, "target": "contact", "contactType": "PHONE"},
                        {"index": 2, "target": "gender"}
                    ],
                    "genderValues": {"м": "MALE", "ж": "FEMALE"}
                }),
            )
        } else {
            vec![Part::text(last_result(messages))]
        }
    }));
    let service = f.service(Some(model));
    let upload = f.upload(&f.owner, "клиенты.csv", csv.into()).await;
    let dialog = service.create(&f.owner).await.unwrap();
    let answered = service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "", vec![upload]))
        .await
        .unwrap();
    assert_eq!(answered.messages[0].attachments, ["клиенты.csv"]);
    let summary: Value = serde_json::from_str(&last(&answered).text).unwrap();
    assert_eq!(summary["errors"], json!({"NAME_REQUIRED": [4]}));
    let AssistantBlock::ImportDraft(draft) = &last(&answered).blocks[0] else {
        panic!("нет карточки импорта: {:?}", last(&answered));
    };
    assert_eq!(
        (
            draft.counts.total,
            draft.counts.ready,
            draft.counts.exists,
            draft.counts.error
        ),
        (4, 2, 1, 1)
    );
    assert_eq!(draft.preview[0].sheet.as_deref(), Some(""));
    assert_eq!(draft.problems[0].existing_client_id, Some(existing));
    assert!(f.files.0.lock().unwrap().is_empty());
    let uploads: i64 = sqlx::query_scalar("SELECT count(*) FROM uploads")
        .fetch_one(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(uploads, 0);
    let kind: String = sqlx::query_scalar("SELECT kind FROM assistant_import_sources")
        .fetch_one(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(kind, "table");

    sqlx::query(
        "INSERT INTO client_contacts (id, org_id, client_id, type, value, is_primary, position)
         VALUES (uuidv7(), $1, $2, 'PHONE', '89091302213', false, 1)",
    )
    .bind(f.owner.org_id)
    .bind(existing)
    .execute(&f.db.pool)
    .await
    .unwrap();
    assert_eq!(
        code(service.confirm_import(&f.owner, draft.draft_id).await),
        "ASSISTANT_IMPORT_DRAFT_STALE"
    );
    sqlx::query("DELETE FROM client_contacts WHERE value = '89091302213'")
        .execute(&f.db.pool)
        .await
        .unwrap();
    assert_eq!(
        service
            .confirm_import(&f.owner, draft.draft_id)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        service
            .confirm_import(&f.owner, draft.draft_id)
            .await
            .unwrap(),
        2
    );
    let names: Vec<String> = f.clients().await.into_iter().map(|it| it.1).collect();
    assert_eq!(names, ["Иванова Мария", "Петров Пётр", "Старый Клиент"]);
    let colleague = f.colleague(true).await;
    assert_eq!(
        code(service.confirm_import(&colleague, draft.draft_id).await),
        "ASSISTANT_DIALOG_UNAVAILABLE"
    );
}

#[tokio::test]
async fn photos_need_recognition_and_bad_attachments_spend_no_quota() {
    let f = Fixture::new().await;
    let service = f.service(Some(Arc::new(ScriptedModel::new(vec![text(
        "Вижу таблицу",
    )]))));
    let dialog = service.create(&f.owner).await.unwrap();
    let photo = |page: u8| vec![0xFF, 0xD8, 0xFF, page];
    let first = f.upload(&f.owner, "1.jpg", photo(1)).await;
    let send = |attachments: Vec<UploadId>| {
        service
            .clone()
            .send(f.owner.clone(), message(dialog.id, "Импорт", attachments))
    };
    assert_eq!(
        code(send(vec![first]).await),
        "ASSISTANT_IMPORT_RECOGNITION_UNAVAILABLE"
    );
    let junk = f.upload(&f.owner, "a.bin", vec![0, 1, 2]).await;
    assert_eq!(
        code(send(vec![junk]).await),
        "ASSISTANT_IMPORT_UNSUPPORTED_FORMAT"
    );
    let table = f.upload(&f.owner, "a.csv", "ФИО\nИван\n".into()).await;
    assert_eq!(
        code(send(vec![first, table]).await),
        "ASSISTANT_IMPORT_ATTACHMENT_SET"
    );
    let mut many = Vec::new();
    for page in 0..11 {
        many.push(f.upload(&f.owner, "p.jpg", photo(page)).await);
    }
    assert_eq!(code(send(many).await), "ASSISTANT_IMPORT_TOO_MANY_PHOTOS");
    assert_eq!(
        service.settings(&f.owner).await.unwrap().accepted_messages,
        0
    );

    let recognizing = f.service_with(
        Some(Arc::new(ScriptedModel::new(vec![text("Вижу таблицу")]))),
        Some(PhotoRecognizer::new(
            Arc::new(ImageModel(|page| {
                format!(r#"{{"rows":[["ФИО"],["Клиент {page}"]],"uncertain":[]}}"#)
            })),
            "openai",
        )),
    );
    let second = f.upload(&f.owner, "2.jpg", photo(2)).await;
    let answered = recognizing
        .clone()
        .send(f.owner.clone(), message(dialog.id, "", vec![first, second]))
        .await
        .unwrap();
    assert_eq!(last(&answered).text, "Вижу таблицу");
    let data: String =
        sqlx::query_scalar("SELECT data::text FROM assistant_import_sources WHERE kind = 'photo'")
            .fetch_one(&f.db.pool)
            .await
            .unwrap();
    assert!(
        data.contains("Клиент 1") && data.contains("Клиент 2"),
        "{data}"
    );
}

#[tokio::test]
async fn help_article_is_read_only_and_kept_out_of_history() {
    let f = Fixture::new().await;
    let article = crate::help::contents(Lang::Ru)[0].articles[0].clone();
    let id = article.id.clone();
    let model = Arc::new(FnModel::new(move |messages: &[Message]| {
        if tool_rounds(messages) == 0
            && !serde_json::to_string(messages).unwrap().contains("Спасибо")
        {
            tool_call("help_article", json!({ "id": id }))
        } else {
            vec![Part::text("Ответ по статье")]
        }
    }));
    let service = f.service(Some(model.clone()));
    let dialog = service.create(&f.owner).await.unwrap();
    service
        .clone()
        .send(
            f.owner.clone(),
            message(dialog.id, "Как добавить клиента?", vec![]),
        )
        .await
        .unwrap();
    service
        .clone()
        .send(f.owner.clone(), message(dialog.id, "Спасибо", vec![]))
        .await
        .unwrap();
    let requests = model.requests.lock().unwrap().clone();
    let Message::System { parts, .. } = &requests[0][0] else {
        panic!("нет инструкции");
    };
    let system = provider::output(parts);
    assert!(system.contains(&format!("{} — {}", article.id, article.title)));
    assert!(system.contains("Reply in ru."));
    assert!(last_result(&requests[1]).starts_with(&format!("# {}\n\n", article.title)));
    let history: Vec<String> =
        sqlx::query_scalar("SELECT provider_history::text FROM assistant_messages WHERE role = 'assistant' ORDER BY position")
            .fetch_all(&f.db.pool)
            .await
            .unwrap();
    assert!(
        history.iter().all(|it| !it.contains("help_article")),
        "{history:?}"
    );
    assert!(
        !serde_json::to_string(&requests[2])
            .unwrap()
            .contains("help_article\"")
    );
    let clients = f.clients().await;
    assert!(clients.is_empty());
}

#[tokio::test]
async fn every_operation_is_routed_and_needs_employee_token() {
    let db = PgPoolOptions::new()
        .connect_lazy("postgres://localhost/unused")
        .unwrap();
    let app = crate::app(Arc::new(
        AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap(),
    ));
    let operations = [
        (Method::POST, "/api/assistant/dialogs/create"),
        (Method::GET, "/api/assistant/dialogs/current"),
        (Method::POST, "/api/assistant/drafts/confirm"),
        (Method::POST, "/api/assistant/imports/confirm"),
        (Method::POST, "/api/assistant/messages/send"),
        (Method::GET, "/api/assistant/settings"),
        (Method::POST, "/api/assistant/settings/update"),
        (Method::GET, "/api/assistant/status"),
    ];
    for (method, path) in operations {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        let status = app.clone().oneshot(request).await.unwrap().status();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
}
