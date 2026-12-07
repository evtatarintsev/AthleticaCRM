//! LLM-ассистент CRM — аналог пакета `assistant` Kotlin: клиент модели и цикл инструментов ([`provider`]),
//! хранилище диалогов ([`storage`]), карточка клиента ([`client_drafts`]), импорт клиентов ([`imports`]),
//! инструменты хода ([`tools`]) и реализация `AssistantApi` ([`AssistantService`]).
//!
//! Транзакции короткие, обращения к модели идут между ними. Перед каждой командой и каждым инструментом сотрудник
//! перечитывается из базы ([`AssistantService::access`]): право `CAN_USE_ASSISTANT`, активность, включённость
//! ассистента организации. Диалоги и карточки — только свои, вложения — только свои ещё не использованные
//! загрузки. Ход после приёма сообщения выполняется отдельной задачей: обрыв соединения не прерывает его, ответ
//! сохраняется в диалоге.

pub mod client_drafts;
pub mod imports;
pub mod provider;
pub mod storage;
#[cfg(test)]
mod tests;
pub mod tools;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

use api::generated::assistant::{AssistantApi, assistant_routes};
use api::generated::models::{
    AssistantConfirmRequest, AssistantConfirmResponse, AssistantDialogResponse,
    AssistantImportConfirmRequest, AssistantImportConfirmResponse, AssistantSendRequest,
    AssistantSettingsRequest, AssistantSettingsResponse, AssistantStatusResponse,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::{RawUuid, UploadId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::kotlin_trim;
use axum::Router;
use domain::clients::CLIENT_CUSTOM_FIELD_ENTITY_TYPE;
use domain::custom_fields;
use domain::storage::FileStorage;
use i18n::org::EMPLOYEE_NOT_FOUND;
use jiff::SignedDuration;
use serde_json::Value;
use sqlx::{PgConnection, PgPool};

use self::imports::drafts::{self, AttachedUpload};
use self::imports::files::{self, Attachment, AttachmentKind, MAX_BYTES, MAX_IMAGES};
use self::imports::recognizer::{PhotoRecognizer, RecognitionError};
use self::imports::source::ImportSource;
use self::provider::runner::{ATTACHMENTS_MAX_TOKENS, DEFAULT_MAX_TOKENS, Turn, TurnError, run};
use self::provider::{ChatModel, ToolDescriptor};
use self::storage::{ATTACHMENTS_TURN_DEADLINE, AssistantStorage, TURN_DEADLINE};
use self::tools::{HELP_ARTICLE, TurnTools};
use crate::auth::employee_actor;
use crate::help::HelpArticles;
use crate::state::AppState;

/// Ошибка ассистента `ASSISTANT_<reason>` (`assistantError` Kotlin).
pub fn assistant_error(reason: &str) -> AppError {
    AppError::domain(
        format!("ASSISTANT_{reason}"),
        format!("AI assistant: {reason}"),
    )
}

/// Запас между концом хода модели и сроком хода в базе: ответ успевает сохраниться.
const FINISH_MARGIN: SignedDuration = SignedDuration::from_secs(5);

/// Будущее операции в транзакции [`AssistantService::in_access`].
pub type TxFuture<'c, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'c>>;

/// Прикладная оркестрация ассистента — `AssistantService` Kotlin.
pub struct AssistantService {
    /// Пул базы.
    db: PgPool,
    /// Бизнес-часы.
    clock: Arc<dyn Clock>,
    /// Модель хода; `None` — подключения нет, ассистент недоступен.
    model: Option<Arc<dyn ChatModel>>,
    /// Распознавание фото; `None` — фото отклоняются до приёма сообщения.
    recognizer: Option<PhotoRecognizer>,
    /// Объектное хранилище вложений.
    files: Arc<dyn FileStorage>,
    /// Справка для инструмента `help_article`.
    help: Arc<HelpArticles>,
    /// Описания инструментов хода.
    descriptors: Vec<ToolDescriptor>,
}

/// Сбой хода до ответа модели.
enum Failure {
    /// Ошибка приложения: бизнес-ошибка — её код, внутренняя — сбой провайдера.
    App(AppError),
    /// Сбой цикла инструментов.
    Turn(TurnError),
    /// Сбой распознавания фото.
    Recognition(RecognitionError),
}

impl From<AppError> for Failure {
    fn from(err: AppError) -> Self {
        Self::App(err)
    }
}

/// Принятое сообщение: всё, что нужно ходу после короткой транзакции приёма.
struct Accepted {
    /// Диалог.
    dialog: RawUuid,
    /// Ход.
    message: RawUuid,
    /// Текст сотрудника.
    text: String,
    /// Истории прежних обменов.
    history: Vec<String>,
    /// Определения доп. полей организации — JSON.
    fields: String,
    /// Прочитанные вложения.
    files: Vec<Attachment>,
    /// Загрузки вложений.
    uploads: Vec<AttachedUpload>,
    /// Строки таблицы, прочитанные до приёма; у фото — `None`.
    table: Option<ImportSource>,
    /// Срок хода.
    deadline: SignedDuration,
}

impl AssistantService {
    /// Сервис над базой [db] и часами [clock] с моделью [model], распознаванием [recognizer], хранилищем
    /// [files] и справкой [help].
    pub fn new(
        db: PgPool,
        clock: Arc<dyn Clock>,
        model: Option<Arc<dyn ChatModel>>,
        recognizer: Option<PhotoRecognizer>,
        files: Arc<dyn FileStorage>,
        help: Arc<HelpArticles>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            db,
            clock,
            model,
            recognizer,
            files,
            help,
            descriptors: tools::descriptors()?,
        })
    }

    /// Есть ли подключение к модели.
    fn available(&self) -> bool {
        self.model.is_some()
    }

    /// Хранилище диалогов сотрудника [ctx] на текущий момент.
    fn storage<'a>(&self, ctx: &'a EmployeeCtx) -> AssistantStorage<'a> {
        AssistantStorage {
            ctx,
            now: self.clock.now(),
        }
    }

    /// Статус доступен с сессией, даже без ключа модели и права использования; `permitted` — снимок сотрудника
    /// из контекста запроса, команды перепроверяют доступ.
    pub async fn status(&self, ctx: &EmployeeCtx) -> Result<AssistantStatusResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let settings = self
            .storage(ctx)
            .settings(&mut tx, self.available(), false)
            .await?;
        tx.commit().await?;
        Ok(AssistantStatusResponse {
            available: self.available(),
            enabled: settings.enabled,
            permitted: ctx.employee.is_active
                && ctx.employee.has_permission(UserPermission::CanUseAssistant),
        })
    }

    /// Настройки и расход организации — только владельцу.
    pub async fn settings(&self, ctx: &EmployeeCtx) -> Result<AssistantSettingsResponse, AppError> {
        let mut tx = self.db.begin().await?;
        self.require_owner(ctx, &mut tx).await?;
        let settings = self
            .storage(ctx)
            .settings(&mut tx, self.available(), false)
            .await?;
        tx.commit().await?;
        Ok(settings)
    }

    /// Меняет настройки владельцем; включение без подключения — `ASSISTANT_UNAVAILABLE`, выключение возможно
    /// всегда.
    pub async fn update_settings(
        &self,
        ctx: &EmployeeCtx,
        request: AssistantSettingsRequest,
    ) -> Result<AssistantSettingsResponse, AppError> {
        let mut tx = self.db.begin().await?;
        self.require_owner(ctx, &mut tx).await?;
        if request.enabled && !self.available() {
            return Err(assistant_error("UNAVAILABLE"));
        }
        let storage = self.storage(ctx);
        storage
            .update_settings(&mut tx, request.enabled, request.daily_message_limit)
            .await?;
        let settings = storage.settings(&mut tx, self.available(), false).await?;
        tx.commit().await?;
        Ok(settings)
    }

    /// Последний личный диалог — после закрытия панели или рестарта.
    pub async fn current(&self, ctx: &EmployeeCtx) -> Result<AssistantDialogResponse, AppError> {
        self.in_access(ctx, |storage, tx| {
            Box::pin(async move { storage.current(tx).await })
        })
        .await
    }

    /// Новый диалог; прежняя история остаётся на сервере.
    pub async fn create(&self, ctx: &EmployeeCtx) -> Result<AssistantDialogResponse, AppError> {
        self.in_access(ctx, |storage, tx| {
            Box::pin(async move { storage.create(tx).await })
        })
        .await
    }

    /// Подтверждение карточки клиента [client] кнопкой: без модели и расхода квоты.
    pub async fn confirm(
        &self,
        ctx: &EmployeeCtx,
        client: athletica_core::ids::ClientId,
    ) -> Result<athletica_core::ids::ClientId, AppError> {
        self.in_access(ctx, |storage, tx| {
            Box::pin(async move {
                let dialog = client_drafts::dialog_of(storage.ctx, tx, client).await?;
                client_drafts::save(storage, tx, dialog, client, None).await
            })
        })
        .await
        .map(|created| created.client_id)
    }

    /// Подтверждение пакетной карточки [draft] кнопкой: без модели и расхода квоты; число созданных клиентов.
    pub async fn confirm_import(&self, ctx: &EmployeeCtx, draft: RawUuid) -> Result<i32, AppError> {
        self.in_access(ctx, |storage, tx| {
            Box::pin(async move {
                let dialog = drafts::dialog_of(storage.ctx, tx, draft).await?;
                drafts::save(storage, tx, dialog, draft, None).await
            })
        })
        .await
        .map(|completed| completed.created)
    }

    /// Принимает сообщение [request] атомарно (квота, ход), затем выполняет ограниченный ход без открытой
    /// транзакции. Вложения проверяются до приёма: недопустимый набор не расходует квоту. Ход идёт отдельной
    /// задачей и заканчивается раньше срока хода в базе, чтобы успеть сохранить ответ.
    pub async fn send(
        self: Arc<Self>,
        ctx: EmployeeCtx,
        request: AssistantSendRequest,
    ) -> Result<AssistantDialogResponse, AppError> {
        let (uploads, files) = self.attachments(&ctx, &request.attachments).await?;
        let table = match files.as_slice() {
            [file] if file.kind != AttachmentKind::Image => Some(files::table(file)?),
            _ => None,
        };
        let deadline = if files.is_empty() {
            TURN_DEADLINE
        } else {
            ATTACHMENTS_TURN_DEADLINE
        };
        let dialog = request.dialog_id;
        let text = request.text;
        let names: Vec<String> = uploads.iter().map(|it| it.original_name.clone()).collect();
        let available = self.available();
        let input = text.clone();
        let (message, history, fields) = self
            .in_access(&ctx, move |storage, tx| {
                Box::pin(async move {
                    let message = storage
                        .accept(tx, dialog, &input, available, &names, deadline)
                        .await?;
                    let history = storage.history(tx, dialog).await?;
                    let fields =
                        custom_fields::all(storage.ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE)
                            .await?;
                    let fields = Value::Array(
                        fields
                            .iter()
                            .map(|it| Value::Object(it.compact_json()))
                            .collect(),
                    );
                    Ok((message, history, fields.to_string()))
                })
            })
            .await?;
        let accepted = Accepted {
            dialog,
            message,
            text,
            history,
            fields,
            files,
            uploads,
            table,
            deadline,
        };
        let service = self.clone();
        tokio::spawn(async move { service.turn(&ctx, accepted).await })
            .await
            .map_err(|err| AppError::Internal(err.into()))?
    }

    /// Ход принятого сообщения [accepted]: ответ модели или код сбоя сохраняется в ходе, возвращается диалог. В
    /// журнал попадает только вид сбоя: сообщение провайдера может содержать данные клиентов.
    async fn turn(
        &self,
        ctx: &EmployeeCtx,
        accepted: Accepted,
    ) -> Result<AssistantDialogResponse, AppError> {
        let Accepted {
            dialog,
            message,
            text,
            history,
            fields,
            files,
            uploads,
            table,
            deadline,
        } = accepted;
        let started = Instant::now();
        let contents = self
            .help
            .contents(ctx.lang)
            .iter()
            .flat_map(|section| &section.articles)
            .map(|article| format!("{} — {}", article.id, article.title))
            .collect::<Vec<_>>()
            .join("\n");
        let mut tools = TurnTools {
            service: self,
            ctx,
            dialog,
            message,
            blocks: Vec::new(),
        };
        let limit = (deadline - FINISH_MARGIN).unsigned_abs();
        let outcome = tokio::time::timeout(limit, async {
            let model = self
                .model
                .clone()
                .ok_or_else(|| assistant_error("UNAVAILABLE"))?;
            let sample = if files.is_empty() {
                None
            } else {
                Some(
                    self.source(ctx, dialog, message, &files, &uploads, table)
                        .await?,
                )
            };
            let input = [
                Some(kotlin_trim(&text).to_owned()).filter(|it| !it.is_empty()),
                sample,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n\n");
            let turn = Turn {
                text: &input,
                language: ctx.lang.code(),
                history: &history,
                fields: &fields,
                help: &contents,
                help_tool: HELP_ARTICLE,
                max_tokens: if files.is_empty() {
                    DEFAULT_MAX_TOKENS
                } else {
                    ATTACHMENTS_MAX_TOKENS
                },
            };
            run(model.as_ref(), turn, &mut tools)
                .await
                .map_err(Failure::Turn)
        })
        .await;
        let (answer, exchange, error) = match outcome {
            Ok(Ok(result)) => (result.text, result.history, None),
            Err(_) => (
                String::new(),
                "[]".to_owned(),
                Some("ASSISTANT_TIMEOUT".to_owned()),
            ),
            Ok(Err(failure)) => {
                let code = match failure {
                    Failure::App(AppError::Internal(_)) => Err("internal".to_owned()),
                    Failure::App(err) => Ok(err.code().to_owned()),
                    Failure::Turn(err) => Err(err.log_code()),
                    Failure::Recognition(err) => Err(err.kind()),
                };
                let code = code.unwrap_or_else(|kind| {
                    tracing::warn!("assistant turn={message} failure={kind}");
                    "ASSISTANT_PROVIDER_FAILURE".to_owned()
                });
                (String::new(), "[]".to_owned(), Some(code))
            }
        };
        let mut tx = self.db.begin().await?;
        let storage = self.storage(ctx);
        storage
            .finish(
                &mut tx,
                dialog,
                message,
                &answer,
                &tools.blocks,
                &exchange,
                error.as_deref(),
            )
            .await?;
        let response = storage.dialog(&mut tx, dialog).await?;
        tx.commit().await?;
        tracing::info!(
            "assistant turn={message} status={} durationMs={}",
            error.as_deref().unwrap_or("completed"),
            started.elapsed().as_millis()
        );
        Ok(response)
    }

    /// Проверяет вложения [ids] до приёма сообщения: свои неиспользованные загрузки, размер, тип по содержимому,
    /// допустимый набор и наличие распознавания для фото. Файлы читаются вне транзакции; при наборе больше
    /// [`MAX_IMAGES`] читается только первый — по нему выбирается код ошибки.
    async fn attachments(
        &self,
        ctx: &EmployeeCtx,
        ids: &[UploadId],
    ) -> Result<(Vec<AttachedUpload>, Vec<Attachment>), AppError> {
        if ids.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        let requested = ids.to_vec();
        let uploads = self
            .in_access(ctx, move |storage, tx| {
                Box::pin(async move { drafts::uploads(storage.ctx, tx, &requested).await })
            })
            .await?;
        if uploads.iter().any(|it| it.size_bytes > MAX_BYTES) {
            return Err(assistant_error("IMPORT_FILE_TOO_BIG"));
        }
        let too_many = uploads.len() > MAX_IMAGES;
        let mut files = Vec::new();
        for upload in uploads
            .iter()
            .take(if too_many { 1 } else { uploads.len() })
        {
            let bytes = self.files.get_object(&upload.object_key).await?;
            let (kind, mime_type) = files::detect(&bytes)
                .ok_or_else(|| assistant_error("IMPORT_UNSUPPORTED_FORMAT"))?;
            files.push(Attachment {
                name: upload.original_name.clone(),
                bytes,
                kind,
                mime_type,
            });
        }
        let first_is_image = files
            .first()
            .is_some_and(|it| it.kind == AttachmentKind::Image);
        if too_many {
            return Err(assistant_error(if first_is_image {
                "IMPORT_TOO_MANY_PHOTOS"
            } else {
                "IMPORT_ATTACHMENT_SET"
            }));
        }
        files::check_set(&files.iter().map(|it| it.kind).collect::<Vec<_>>())?;
        if first_is_image && self.recognizer.is_none() {
            return Err(assistant_error("IMPORT_RECOGNITION_UNAVAILABLE"));
        }
        Ok((uploads, files))
    }

    /// Строки вложений (таблица [table] уже прочитана, фото распознаются здесь): сохраняет источник диалога,
    /// удаляет загрузки и возвращает недоверенный блок структуры источника для модели.
    async fn source(
        &self,
        ctx: &EmployeeCtx,
        dialog: RawUuid,
        message: RawUuid,
        files: &[Attachment],
        uploads: &[AttachedUpload],
        table: Option<ImportSource>,
    ) -> Result<String, Failure> {
        let (source, kind) = match table {
            Some(table) => (table, "table"),
            None => {
                let recognizer = self
                    .recognizer
                    .as_ref()
                    .ok_or_else(|| assistant_error("IMPORT_RECOGNITION_UNAVAILABLE"))?;
                let source = recognizer
                    .source(files)
                    .await
                    .map_err(Failure::Recognition)?;
                files::check_rows(&source)?;
                (source, "photo")
            }
        };
        let (stored, attached) = (source.clone(), uploads.to_vec());
        let id = self
            .in_access(ctx, move |storage, tx| {
                Box::pin(async move {
                    drafts::save_source(storage, tx, dialog, message, kind, &stored, &attached)
                        .await
                })
            })
            .await?;
        for upload in uploads {
            if let Err(err) = self.files.delete_object(&upload.object_key).await {
                tracing::warn!(
                    "assistant turn={message} upload cleanup failure={}",
                    err.code()
                );
            }
        }
        Ok(source.sample(id.0, kind))
    }

    /// Операция [op] в своей транзакции после перепроверки доступа: хранилище получает контекст с перечитанным
    /// сотрудником.
    pub(crate) async fn in_access<T>(
        &self,
        ctx: &EmployeeCtx,
        op: impl for<'c> FnOnce(AssistantStorage<'c>, &'c mut PgConnection) -> TxFuture<'c, T>,
    ) -> Result<T, AppError> {
        let mut tx = self.db.begin().await?;
        let access = self.access(ctx, &mut tx).await?;
        let result = op(self.storage(&access), &mut tx).await?;
        tx.commit().await?;
        Ok(result)
    }

    /// Перечитывает сотрудника: неактивный или без права — `ASSISTANT_FORBIDDEN`, без подключения —
    /// `ASSISTANT_UNAVAILABLE`, выключенный ассистент — `ASSISTANT_DISABLED`. Блокировка настроек сериализует квоту и
    /// отключение. Возвращает контекст с актуальным сотрудником.
    async fn access(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
    ) -> Result<EmployeeCtx, AppError> {
        let employee = employee_actor(tx, ctx.org_id, ctx.employee.id)
            .await?
            .ok_or_else(|| {
                AppError::domain("EMPLOYEE_NOT_FOUND", EMPLOYEE_NOT_FOUND.get(ctx.lang))
            })?;
        if !employee.is_active || !employee.has_permission(UserPermission::CanUseAssistant) {
            return Err(assistant_error("FORBIDDEN"));
        }
        if !self.available() {
            return Err(assistant_error("UNAVAILABLE"));
        }
        if !self.storage(ctx).settings(tx, true, true).await?.enabled {
            return Err(assistant_error("DISABLED"));
        }
        Ok(EmployeeCtx {
            employee,
            ..ctx.clone()
        })
    }

    /// Владелец по актуальной записи, включая активность; иначе — `ASSISTANT_FORBIDDEN`.
    async fn require_owner(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
    ) -> Result<(), AppError> {
        let employee = employee_actor(tx, ctx.org_id, ctx.employee.id)
            .await?
            .ok_or_else(|| {
                AppError::domain("EMPLOYEE_NOT_FOUND", EMPLOYEE_NOT_FOUND.get(ctx.lang))
            })?;
        if !employee.is_active || !employee.is_owner {
            return Err(assistant_error("FORBIDDEN"));
        }
        Ok(())
    }
}

/// Маршруты ассистента над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    assistant_routes(state.clone(), state.clone())
}

impl AssistantApi for AppState {
    async fn dialogs_create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AssistantDialogResponse, AppError> {
        self.assistant.create(&ctx).await
    }

    async fn dialogs_current(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AssistantDialogResponse, AppError> {
        self.assistant.current(&ctx).await
    }

    async fn drafts_confirm(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssistantConfirmRequest,
    ) -> Result<AssistantConfirmResponse, AppError> {
        Ok(AssistantConfirmResponse {
            client_id: self.assistant.confirm(&ctx, body.client_id).await?,
        })
    }

    async fn imports_confirm(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssistantImportConfirmRequest,
    ) -> Result<AssistantImportConfirmResponse, AppError> {
        Ok(AssistantImportConfirmResponse {
            created: self.assistant.confirm_import(&ctx, body.draft_id).await?,
        })
    }

    async fn messages_send(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssistantSendRequest,
    ) -> Result<AssistantDialogResponse, AppError> {
        self.assistant.clone().send(ctx, body).await
    }

    async fn settings(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AssistantSettingsResponse, AppError> {
        self.assistant.settings(&ctx).await
    }

    async fn settings_update(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AssistantSettingsRequest,
    ) -> Result<AssistantSettingsResponse, AppError> {
        self.assistant.update_settings(&ctx, body).await
    }

    async fn status(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AssistantStatusResponse, AppError> {
        self.assistant.status(&ctx).await
    }
}
