//! SQL только по таблицам ассистента — аналог `assistant/storage/AssistantStorage.kt`. Каждый запрос ограничен
//! организацией, а диалог — ещё и сотрудником ([`AssistantStorage::lock_dialog`]). Форматы JSON-колонок — как у
//! Kotlin: блоки и вложения сообщений, история обмена провайдера.

use std::collections::HashMap;

use api::generated::models::{
    AssistantBlock, AssistantDialogResponse, AssistantDraftStatus, AssistantMessage,
    AssistantSettingsResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, RawUuid};
use athletica_core::values::kotlin_trim;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use serde::de::DeserializeOwned;
use sqlx::PgConnection;

use super::assistant_error;

/// Срок жизни хода от приёма сообщения; после него ответ модели не сохраняется.
pub const TURN_DEADLINE: SignedDuration = SignedDuration::from_secs(45);
/// Срок хода с вложениями: распознавание фото и подготовка импорта не укладываются в обычный.
pub const ATTACHMENTS_TURN_DEADLINE: SignedDuration = SignedDuration::from_secs(180);
/// Наибольшая длина сообщения в символах UTF-16.
const MAX_TEXT: usize = 4000;
/// Таблицы карточек: ожидающая карточка диалога одна на обе.
const DRAFT_TABLES: [&str; 2] = ["assistant_client_drafts", "assistant_import_drafts"];

/// Строка сообщения: id, роль, текст, статус, блоки JSON, код ошибки, вложения JSON.
type MessageRow = (
    RawUuid,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
);

/// Хранилище диалогов сотрудника [`AssistantStorage::ctx`] на момент [`AssistantStorage::now`].
#[derive(Clone, Copy)]
pub struct AssistantStorage<'a> {
    /// Контекст сотрудника.
    pub ctx: &'a EmployeeCtx,
    /// Бизнес-«сейчас».
    pub now: Timestamp,
}

impl AssistantStorage<'_> {
    /// Настройки организации (по умолчанию выключены) и расход за сегодня; [lock] блокирует строку перед
    /// проверкой квоты. [available] — есть ли подключение к модели.
    pub async fn settings(
        &self,
        tx: &mut PgConnection,
        available: bool,
        lock: bool,
    ) -> Result<AssistantSettingsResponse, AppError> {
        let org = self.ctx.org_id;
        sqlx::query("INSERT INTO assistant_settings(org_id) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(org)
            .execute(&mut *tx)
            .await?;
        let sql = format!(
            "SELECT enabled, daily_message_limit FROM assistant_settings WHERE org_id = $1{}",
            if lock { " FOR UPDATE" } else { "" }
        );
        let (enabled, limit): (bool, i32) =
            sqlx::query_as(&sql).bind(org).fetch_one(&mut *tx).await?;
        let date = domain::org::today(self.ctx, tx, self.now).await?;
        let used: Option<i32> = sqlx::query_scalar(
            "SELECT accepted_messages FROM assistant_usage WHERE org_id = $1 AND local_date = $2",
        )
        .bind(org)
        .bind(date.to_sqlx())
        .fetch_optional(&mut *tx)
        .await?;
        Ok(AssistantSettingsResponse {
            available,
            enabled,
            daily_message_limit: limit,
            accepted_messages: used.unwrap_or(0),
        })
    }

    /// Сохраняет настройки организации; предел не больше нуля — `ASSISTANT_VALIDATION`.
    pub async fn update_settings(
        &self,
        tx: &mut PgConnection,
        enabled: bool,
        limit: i32,
    ) -> Result<(), AppError> {
        if limit <= 0 {
            return Err(assistant_error("VALIDATION"));
        }
        sqlx::query(
            "INSERT INTO assistant_settings(org_id, enabled, daily_message_limit) VALUES ($1, $2, $3)
             ON CONFLICT (org_id) DO UPDATE SET enabled = $2, daily_message_limit = $3",
        )
        .bind(self.ctx.org_id)
        .bind(enabled)
        .bind(limit)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// Последний диалог сотрудника; первый создаётся при необходимости.
    pub async fn current(
        &self,
        tx: &mut PgConnection,
    ) -> Result<AssistantDialogResponse, AppError> {
        let id: Option<RawUuid> = sqlx::query_scalar(
            "SELECT id FROM assistant_dialogs WHERE org_id = $1 AND employee_id = $2
             ORDER BY created_at DESC, id DESC LIMIT 1",
        )
        .bind(self.ctx.org_id)
        .bind(self.ctx.employee.id)
        .fetch_optional(&mut *tx)
        .await?;
        match id {
            Some(id) => self.dialog(tx, id).await,
            None => self.create(tx).await,
        }
    }

    /// Новый личный диалог; прошлые диалоги сохраняются на сервере.
    pub async fn create(&self, tx: &mut PgConnection) -> Result<AssistantDialogResponse, AppError> {
        let id = RawUuid::generate();
        sqlx::query("INSERT INTO assistant_dialogs(id, org_id, employee_id) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(self.ctx.employee.id)
            .execute(tx)
            .await?;
        Ok(AssistantDialogResponse {
            id,
            messages: Vec::new(),
        })
    }

    /// Блокирует диалог [id] и тем же запросом проверяет его владельца (`ASSISTANT_DIALOG_UNAVAILABLE`); просроченный
    /// ход завершается ошибкой `ASSISTANT_TIMEOUT`, чтобы поздний ответ не оживил его.
    pub async fn lock_dialog(&self, tx: &mut PgConnection, id: RawUuid) -> Result<(), AppError> {
        let found: Option<RawUuid> = sqlx::query_scalar(
            "SELECT id FROM assistant_dialogs WHERE id = $1 AND org_id = $2 AND employee_id = $3 FOR UPDATE",
        )
        .bind(id)
        .bind(self.ctx.org_id)
        .bind(self.ctx.employee.id)
        .fetch_optional(&mut *tx)
        .await?;
        if found.is_none() {
            return Err(assistant_error("DIALOG_UNAVAILABLE"));
        }
        sqlx::query(
            "UPDATE assistant_messages SET status = 'failed', error_code = 'ASSISTANT_TIMEOUT'
             WHERE dialog_id = $1 AND org_id = $2 AND status = 'processing' AND deadline <= $3",
        )
        .bind(id)
        .bind(self.ctx.org_id)
        .bind(self.now.to_sqlx())
        .execute(&mut *tx)
        .await?;
        for table in DRAFT_TABLES {
            sqlx::query(&format!(
                "UPDATE {table} SET status = 'superseded'
                 WHERE dialog_id = $1 AND org_id = $2 AND status = 'pending' AND message_id IN (
                     SELECT id FROM assistant_messages WHERE dialog_id = $1 AND org_id = $2 AND status = 'failed'
                 )"
            ))
            .bind(id)
            .bind(self.ctx.org_id)
            .execute(&mut *tx)
            .await?;
        }
        Ok(())
    }

    /// Новая карточка, клиентская или пакетная, заменяет прежнюю ожидающую карточку диалога [dialog].
    pub async fn supersede_pending(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
    ) -> Result<(), AppError> {
        for table in DRAFT_TABLES {
            sqlx::query(&format!(
                "UPDATE {table} SET status = 'superseded' WHERE dialog_id = $1 AND org_id = $2 AND status = 'pending'"
            ))
            .bind(dialog)
            .bind(self.ctx.org_id)
            .execute(&mut *tx)
            .await?;
        }
        Ok(())
    }

    /// Сохранять можно только карточку из завершённого предыдущего обмена ([card] — ход карточки). Прямое
    /// подтверждение без [current] отклоняется, пока в диалоге идёт ход: он может заменить карточку.
    pub async fn require_confirmable(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
        card: RawUuid,
        current: Option<RawUuid>,
    ) -> Result<(), AppError> {
        let confirmable = match current {
            None => {
                self.require_idle(tx, dialog).await?;
                let status: Option<String> = sqlx::query_scalar(
                    "SELECT status FROM assistant_messages WHERE id = $1 AND dialog_id = $2 AND org_id = $3",
                )
                .bind(card)
                .bind(dialog)
                .bind(self.ctx.org_id)
                .fetch_optional(&mut *tx)
                .await?;
                status.as_deref() == Some("completed")
            }
            Some(current) => {
                let earlier: Option<bool> = sqlx::query_scalar(
                    "SELECT old.status = 'completed' AND old.position < current.position
                     FROM assistant_messages old, assistant_messages current
                     WHERE old.id = $1 AND current.id = $2 AND old.dialog_id = $3 AND current.dialog_id = $3
                       AND old.org_id = $4 AND current.org_id = $4",
                )
                .bind(card)
                .bind(current)
                .bind(dialog)
                .bind(self.ctx.org_id)
                .fetch_optional(&mut *tx)
                .await?;
                earlier == Some(true)
            }
        };
        if !confirmable {
            return Err(assistant_error("CONFIRMATION_REQUIRED"));
        }
        Ok(())
    }

    /// Сообщения диалога [id] с актуальными состояниями карточек: карточки без записи — заменённые.
    pub async fn dialog(
        &self,
        tx: &mut PgConnection,
        id: RawUuid,
    ) -> Result<AssistantDialogResponse, AppError> {
        self.lock_dialog(tx, id).await?;
        let org = self.ctx.org_id;
        let drafts: HashMap<ClientId, String> = sqlx::query_as(
            "SELECT client_id, status FROM assistant_client_drafts WHERE dialog_id = $1 AND org_id = $2",
        )
        .bind(id)
        .bind(org)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
        let imports: HashMap<RawUuid, String> = sqlx::query_as(
            "SELECT id, status FROM assistant_import_drafts WHERE dialog_id = $1 AND org_id = $2",
        )
        .bind(id)
        .bind(org)
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
        let rows: Vec<MessageRow> = sqlx::query_as(
            "SELECT id, role, text, status, blocks::text, error_code, attachments::text
                 FROM assistant_messages WHERE dialog_id = $1 AND org_id = $2 ORDER BY position",
        )
        .bind(id)
        .bind(org)
        .fetch_all(&mut *tx)
        .await?;
        let status = |stored: Option<&String>| match stored {
            Some(status) => from_name::<AssistantDraftStatus>(status),
            None => Ok(AssistantDraftStatus::Superseded),
        };
        let messages = rows
            .into_iter()
            .map(|(id, role, text, state, blocks, error_code, attachments)| {
                let blocks = from_json::<Vec<AssistantBlock>>(&blocks)?
                    .into_iter()
                    .map(|block| {
                        Ok(match block {
                            AssistantBlock::ClientDraft(mut draft) => {
                                draft.status = status(drafts.get(&draft.client_id))?;
                                AssistantBlock::ClientDraft(draft)
                            }
                            AssistantBlock::ImportDraft(mut draft) => {
                                draft.status = status(imports.get(&draft.draft_id))?;
                                AssistantBlock::ImportDraft(draft)
                            }
                            other => other,
                        })
                    })
                    .collect::<Result<_, AppError>>()?;
                Ok(AssistantMessage {
                    id,
                    role: from_name(&role)?,
                    text,
                    status: from_name(&state)?,
                    blocks,
                    error_code,
                    attachments: from_json(&attachments)?,
                })
            })
            .collect::<Result<_, AppError>>()?;
        Ok(AssistantDialogResponse { id, messages })
    }

    /// В одной транзакции резервирует квоту и сохраняет вход [text] вместе с ходом; возвращает ход. При вложениях
    /// [attachments] (имена файлов) текст может быть пустым; [deadline] — срок хода от приёма.
    #[allow(clippy::too_many_arguments)]
    pub async fn accept(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
        text: &str,
        available: bool,
        attachments: &[String],
        deadline: SignedDuration,
    ) -> Result<RawUuid, AppError> {
        if (kotlin_trim(text).is_empty() && attachments.is_empty())
            || text.encode_utf16().count() > MAX_TEXT
        {
            return Err(assistant_error("VALIDATION"));
        }
        let settings = self.settings(tx, available, true).await?;
        if !settings.enabled {
            return Err(assistant_error("DISABLED"));
        }
        self.lock_dialog(tx, dialog).await?;
        self.require_idle(tx, dialog).await?;
        let date = domain::org::today(self.ctx, tx, self.now).await?;
        let reserved: Option<i32> = sqlx::query_scalar(
            "INSERT INTO assistant_usage(org_id, local_date, accepted_messages) VALUES ($1, $2, 1)
             ON CONFLICT (org_id, local_date) DO UPDATE SET accepted_messages = assistant_usage.accepted_messages + 1
             WHERE assistant_usage.accepted_messages < $3
             RETURNING accepted_messages",
        )
        .bind(self.ctx.org_id)
        .bind(date.to_sqlx())
        .bind(settings.daily_message_limit)
        .fetch_optional(&mut *tx)
        .await?;
        if reserved.is_none() {
            return Err(assistant_error("LIMIT"));
        }
        let deadline = self.now + deadline;
        self.insert_message(
            tx,
            dialog,
            RawUuid::generate(),
            "user",
            text,
            "completed",
            deadline,
            attachments,
        )
        .await?;
        let id = RawUuid::generate();
        self.insert_message(tx, dialog, id, "assistant", "", "processing", deadline, &[])
            .await?;
        Ok(id)
    }

    /// Отклоняет действие (`ASSISTANT_BUSY`), пока в диалоге идёт ход; вызывается под блокировкой
    /// [`AssistantStorage::lock_dialog`].
    pub async fn require_idle(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
    ) -> Result<(), AppError> {
        let busy: Option<RawUuid> = sqlx::query_scalar(
            "SELECT id FROM assistant_messages WHERE dialog_id = $1 AND org_id = $2 AND status = 'processing'",
        )
        .bind(dialog)
        .bind(self.ctx.org_id)
        .fetch_optional(tx)
        .await?;
        if busy.is_some() {
            return Err(assistant_error("BUSY"));
        }
        Ok(())
    }

    /// Записывает одно сообщение принятого хода.
    #[allow(clippy::too_many_arguments)]
    async fn insert_message(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
        id: RawUuid,
        role: &str,
        text: &str,
        status: &str,
        deadline: Timestamp,
        attachments: &[String],
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO assistant_messages(id, dialog_id, org_id, role, text, status, deadline, attachments)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::jsonb)",
        )
        .bind(id)
        .bind(dialog)
        .bind(self.ctx.org_id)
        .bind(role)
        .bind(text)
        .bind(status)
        .bind(deadline.to_sqlx())
        .bind(to_json(&attachments)?)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// Истории последних восьми успешных обменов диалога [dialog] по порядку — без незавершённых вызовов
    /// инструментов.
    pub async fn history(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
    ) -> Result<Vec<String>, AppError> {
        self.lock_dialog(tx, dialog).await?;
        let mut history: Vec<String> = sqlx::query_scalar(
            "SELECT provider_history::text FROM assistant_messages
             WHERE dialog_id = $1 AND org_id = $2 AND role = 'assistant' AND status = 'completed'
             ORDER BY position DESC LIMIT 8",
        )
        .bind(dialog)
        .bind(self.ctx.org_id)
        .fetch_all(tx)
        .await?;
        history.reverse();
        Ok(history)
    }

    /// Ход [message] диалога [dialog] ещё жив; иначе — `ASSISTANT_TIMEOUT`. Проверяется перед каждым инструментом.
    pub async fn require_processing(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
        message: RawUuid,
    ) -> Result<(), AppError> {
        self.lock_dialog(tx, dialog).await?;
        let alive: Option<RawUuid> = sqlx::query_scalar(
            "SELECT id FROM assistant_messages
             WHERE id = $1 AND dialog_id = $2 AND org_id = $3 AND status = 'processing' AND deadline > $4",
        )
        .bind(message)
        .bind(dialog)
        .bind(self.ctx.org_id)
        .bind(self.now.to_sqlx())
        .fetch_optional(tx)
        .await?;
        if alive.is_none() {
            return Err(assistant_error("TIMEOUT"));
        }
        Ok(())
    }

    /// Сохраняет ответ хода [message], только пока ход жив; квота уже принята и не возвращается. [error] — код
    /// сбоя; без него ход завершён.
    #[allow(clippy::too_many_arguments)]
    pub async fn finish(
        &self,
        tx: &mut PgConnection,
        dialog: RawUuid,
        message: RawUuid,
        text: &str,
        blocks: &[AssistantBlock],
        history: &str,
        error: Option<&str>,
    ) -> Result<(), AppError> {
        self.lock_dialog(tx, dialog).await?;
        sqlx::query(
            "UPDATE assistant_messages
             SET text = $1, blocks = $2::jsonb, provider_history = $3::jsonb, status = $4, error_code = $5
             WHERE id = $6 AND dialog_id = $7 AND org_id = $8 AND status = 'processing' AND deadline > $9",
        )
        .bind(text)
        .bind(to_json(&blocks)?)
        .bind(history)
        .bind(if error.is_none() { "completed" } else { "failed" })
        .bind(error)
        .bind(message)
        .bind(dialog)
        .bind(self.ctx.org_id)
        .bind(self.now.to_sqlx())
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// JSON значения [value] для колонки `jsonb`.
pub fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value).map_err(|err| AppError::Internal(err.into()))
}

/// Значение типа [T] из JSON-колонки [json].
pub fn from_json<T: DeserializeOwned>(json: &str) -> Result<T, AppError> {
    serde_json::from_str(json).map_err(|err| AppError::Internal(err.into()))
}

/// Вариант перечисления [T] по имени [name] в колонке — как в JSON.
fn from_name<T: DeserializeOwned>(name: &str) -> Result<T, AppError> {
    serde_json::from_value(serde_json::Value::String(name.to_owned()))
        .map_err(|err| AppError::Internal(err.into()))
}
