//! Пакетные черновики импорта: источник диалога, подготовка карточки, атомарная запись — аналог
//! `ImportDrafts.kt`. Форматы `payload` и `receipt` — как у Kotlin (`StoredImportDraft`, `ImportReceipt`).

use std::collections::{HashMap, HashSet};

use api::generated::models::{
    AssistantBlockImportCompleted, AssistantBlockImportDraft, AssistantDraftStatus,
    AssistantImportCounts, AssistantImportRow, AssistantImportRowStatus,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, RawUuid, UploadId, parse_uuid};
use domain::clients::CLIENT_CUSTOM_FIELD_ENTITY_TYPE;
use domain::custom_fields;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

use super::rows::{
    self, ExistingClients, ImportCandidate, ParsedImport, PossibleDuplicates, PrepareImportArgs,
};
use super::source::ImportSource;
use crate::assistant::assistant_error;
use crate::assistant::client_drafts::create_client;
use crate::assistant::storage::{AssistantStorage, from_json, to_json};

/// Проблемных строк в карточке (`AssistantImportLimits.PROBLEM_ROWS`).
const PROBLEM_ROWS: usize = 200;
/// Готовых строк в превью карточки (`AssistantImportLimits.PREVIEW_ROWS`).
const PREVIEW_ROWS: usize = 20;
/// Сколько номеров строк одного кода ошибки получает модель.
const ERROR_ROWS: usize = 30;

/// Строки черновика и решение о возможных дублях, по которым он повторно проверяется перед записью.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredImportDraft {
    /// Разобранные строки источника со статусами на момент подготовки.
    rows: Vec<AssistantImportRow>,
    /// Стабильные ID будущих клиентов по номеру строки: повтор подтверждения ничего не дублирует.
    client_ids: IndexMap<i32, ClientId>,
    /// Решение о строках, совпавших только по ФИО.
    possible_duplicates: PossibleDuplicates,
    /// Строки, включённые в создание при решении [`PossibleDuplicates::Rows`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    include_duplicate_rows: Vec<i32>,
    /// Подписи доп. полей по ключу для карточки.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    custom_field_labels: IndexMap<String, String>,
}

/// Квитанция пакета.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportReceipt {
    /// Сколько клиентов создано.
    created: i32,
    /// ID созданных клиентов.
    client_ids: Vec<ClientId>,
}

/// Загрузка, приложенная к сообщению: метаданные из таблицы `uploads`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AttachedUpload {
    /// ID загрузки.
    pub id: UploadId,
    /// Ключ объекта в хранилище.
    pub object_key: String,
    /// Исходное имя файла для ленты.
    pub original_name: String,
    /// Размер файла в байтах.
    pub size_bytes: i64,
}

/// Загрузки [ids] сотрудника [ctx], ещё нигде не используемые: чужая, уже прикреплённая к клиенту, сотруднику или
/// задаче загрузка недоступна (`ASSISTANT_IMPORT_FILE_UNAVAILABLE`), потому что после получения строк файл
/// удаляется.
pub async fn uploads(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[UploadId],
) -> Result<Vec<AttachedUpload>, AppError> {
    let raw: Vec<Uuid> = ids.iter().map(|it| it.0).collect();
    let found: HashMap<UploadId, AttachedUpload> = sqlx::query_as::<_, AttachedUpload>(
        "SELECT u.id, u.object_key, u.original_name, u.size_bytes FROM uploads u
         WHERE u.id = ANY($1) AND u.org_id = $2 AND u.uploaded_by = $3
           AND NOT EXISTS (SELECT 1 FROM clients WHERE avatar_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM employees WHERE avatar_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM client_docs WHERE upload_id = u.id)
           AND NOT EXISTS (SELECT 1 FROM task_attachments WHERE upload_id = u.id)",
    )
    .bind(raw)
    .bind(ctx.org_id)
    .bind(ctx.user_id)
    .fetch_all(tx)
    .await?
    .into_iter()
    .map(|it| (it.id, it))
    .collect();
    let mut seen = HashSet::new();
    ids.iter()
        .filter(|id| seen.insert(**id))
        .map(|id| {
            found
                .get(id)
                .cloned()
                .ok_or_else(|| assistant_error("IMPORT_FILE_UNAVAILABLE"))
        })
        .collect()
}

/// Сохраняет строки [source] вида [kind] хода [message] и удаляет записи загрузок [uploads]; объекты удаляет
/// вызывающий код. Возвращает ID источника.
pub async fn save_source(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    dialog: RawUuid,
    message: RawUuid,
    kind: &str,
    source: &ImportSource,
    uploads: &[AttachedUpload],
) -> Result<RawUuid, AppError> {
    let org = storage.ctx.org_id;
    storage.require_processing(tx, dialog, message).await?;
    let id = RawUuid::generate();
    sqlx::query(
        "INSERT INTO assistant_import_sources(id, dialog_id, org_id, message_id, kind, data)
         VALUES ($1, $2, $3, $4, $5, $6::jsonb)",
    )
    .bind(id)
    .bind(dialog)
    .bind(org)
    .bind(message)
    .bind(kind)
    .bind(to_json(source)?)
    .execute(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = uploads.iter().map(|it| it.id.0).collect();
    sqlx::query("DELETE FROM uploads WHERE id = ANY($1) AND org_id = $2")
        .bind(ids)
        .bind(org)
        .execute(tx)
        .await?;
    Ok(id)
}

/// Применяет сопоставление [args] ко всем строкам источника своего диалога и заменяет ожидающую карточку.
/// Возвращает карточку и сводку для модели: без значений строк, кроме имён без пола.
pub async fn prepare(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    dialog: RawUuid,
    message: RawUuid,
    args: PrepareImportArgs,
) -> Result<(AssistantBlockImportDraft, String), AppError> {
    let ctx = storage.ctx;
    storage.require_processing(tx, dialog, message).await?;
    let source_id = parse_uuid(&args.source_id)
        .map(RawUuid::from)
        .ok_or_else(|| assistant_error("VALIDATION"))?;
    let data: Option<String> = sqlx::query_scalar(
        "SELECT data::text FROM assistant_import_sources WHERE id = $1 AND dialog_id = $2 AND org_id = $3",
    )
    .bind(source_id)
    .bind(dialog)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let source: ImportSource =
        from_json(&data.ok_or_else(|| assistant_error("DIALOG_UNAVAILABLE"))?)?;
    let fields = custom_fields::all(ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
    let parsed = rows::parse(&source, &args, &fields)?;
    let mut included = Vec::new();
    for row in &args.include_duplicate_rows {
        if !included.contains(row) {
            included.push(*row);
        }
    }
    let existing = existing(ctx, tx, &parsed.candidates).await?;
    let rows = rows::classify(
        parsed.candidates.clone(),
        &existing,
        args.possible_duplicates,
        &included.iter().copied().collect(),
    );
    let stored = StoredImportDraft {
        client_ids: rows
            .iter()
            .filter(|it| it.client.is_some())
            .map(|it| (it.row, ClientId::generate()))
            .collect(),
        rows,
        possible_duplicates: args.possible_duplicates,
        include_duplicate_rows: included,
        custom_field_labels: fields
            .iter()
            .map(|it| {
                (
                    it.common().field_key.as_str().to_owned(),
                    it.common().label.clone(),
                )
            })
            .collect(),
    };
    let id = RawUuid::generate();
    storage.supersede_pending(tx, dialog).await?;
    sqlx::query(
        "INSERT INTO assistant_import_drafts(id, dialog_id, org_id, message_id, source_id, payload, status)
         VALUES ($1, $2, $3, $4, $5, $6::jsonb, 'pending')",
    )
    .bind(id)
    .bind(dialog)
    .bind(ctx.org_id)
    .bind(message)
    .bind(source_id)
    .bind(to_json(&stored)?)
    .execute(&mut *tx)
    .await?;
    let block = block(id, &stored, AssistantDraftStatus::Pending);
    let summary = summary(&block, &stored.rows, &parsed);
    Ok((block, summary))
}

/// Диалог пакетной карточки [draft] — только у её владельца, без раскрытия чужих ID.
pub async fn dialog_of(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    draft: RawUuid,
) -> Result<RawUuid, AppError> {
    let id: Option<RawUuid> = sqlx::query_scalar(
        "SELECT d.id FROM assistant_import_drafts i
         JOIN assistant_dialogs d ON d.id = i.dialog_id AND d.org_id = i.org_id
         WHERE i.id = $1 AND d.org_id = $2 AND d.employee_id = $3",
    )
    .bind(draft)
    .bind(ctx.org_id)
    .bind(ctx.employee.id)
    .fetch_optional(tx)
    .await?;
    id.ok_or_else(|| assistant_error("DIALOG_UNAVAILABLE"))
}

/// Создаёт всех готовых клиентов карточки [draft_id] в транзакции вызывающего кода; повтор возвращает ту же
/// квитанцию. Если перед записью готовая строка перестала быть готовой — `ASSISTANT_IMPORT_DRAFT_STALE` без записи.
pub async fn save(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    dialog: RawUuid,
    draft_id: RawUuid,
    current: Option<RawUuid>,
) -> Result<AssistantBlockImportCompleted, AppError> {
    let ctx = storage.ctx;
    storage.lock_dialog(tx, dialog).await?;
    if let Some(current) = current {
        storage.require_processing(tx, dialog, current).await?;
    }
    let draft: Option<(String, String, Option<String>, RawUuid)> = sqlx::query_as(
        "SELECT status, payload::text, receipt::text, message_id FROM assistant_import_drafts
         WHERE id = $1 AND dialog_id = $2 AND org_id = $3 FOR UPDATE",
    )
    .bind(draft_id)
    .bind(dialog)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, payload, receipt, card) =
        draft.ok_or_else(|| assistant_error("DIALOG_UNAVAILABLE"))?;
    if status == "executed" {
        let receipt: ImportReceipt = from_json(&receipt.unwrap_or_default())?;
        return Ok(AssistantBlockImportCompleted {
            draft_id,
            created: receipt.created,
        });
    }
    if status != "pending" {
        return Err(assistant_error("DRAFT_SUPERSEDED"));
    }
    storage
        .require_confirmable(tx, dialog, card, current)
        .await?;
    let stored: StoredImportDraft = from_json(&payload)?;
    let candidates: Vec<ImportCandidate> = stored.rows.iter().map(rows::candidate).collect();
    let existing = existing(ctx, tx, &candidates).await?;
    let current = rows::classify(
        candidates,
        &existing,
        stored.possible_duplicates,
        &stored.include_duplicate_rows.iter().copied().collect(),
    );
    let ready_rows = |rows: &[AssistantImportRow]| -> Vec<i32> {
        rows.iter()
            .filter(|it| it.status == AssistantImportRowStatus::Ready)
            .map(|it| it.row)
            .collect()
    };
    if ready_rows(&current) != ready_rows(&stored.rows) {
        return Err(assistant_error("IMPORT_DRAFT_STALE"));
    }
    let mut created = Vec::new();
    for row in stored
        .rows
        .iter()
        .filter(|it| it.status == AssistantImportRowStatus::Ready)
    {
        let (Some(client), Some(id)) = (&row.client, stored.client_ids.get(&row.row)) else {
            return Err(AppError::Internal(anyhow::anyhow!(
                "строка {} черновика импорта без клиента",
                row.row
            )));
        };
        create_client(storage, tx, *id, client.clone()).await?;
        created.push(*id);
    }
    let receipt = ImportReceipt {
        created: i32::try_from(created.len()).unwrap_or(i32::MAX),
        client_ids: created,
    };
    sqlx::query(
        "UPDATE assistant_import_drafts SET status = 'executed', receipt = $1::jsonb
         WHERE id = $2 AND dialog_id = $3 AND org_id = $4",
    )
    .bind(to_json(&receipt)?)
    .bind(draft_id)
    .bind(dialog)
    .bind(ctx.org_id)
    .execute(tx)
    .await?;
    Ok(AssistantBlockImportCompleted {
        draft_id,
        created: receipt.created,
    })
}

/// Один SQL по организации: клиенты с совпадающим нормализованным телефоном или ФИО кандидатов [candidates].
async fn existing(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    candidates: &[ImportCandidate],
) -> Result<ExistingClients, AppError> {
    let mut phones: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for candidate in candidates {
        for phone in &candidate.phones {
            if !phones.contains(phone) {
                phones.push(phone.clone());
            }
        }
        if let Some(name) = &candidate.name_key
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    if phones.is_empty() && names.is_empty() {
        return Ok(ExistingClients::default());
    }
    let found: Vec<(String, String, ClientId)> = sqlx::query_as(
        r"SELECT 'phone' AS kind, digits AS key, client_id FROM (
              SELECT client_id, normalized_phone(value) AS digits FROM client_contacts WHERE org_id = $1 AND type = 'PHONE'
          ) phones WHERE digits = ANY($2)
          UNION ALL
          SELECT 'name', lower(regexp_replace(replace(replace(trim(name), 'ё', 'е'), 'Ё', 'Е'), '\s+', ' ', 'g')), id
          FROM clients
          WHERE org_id = $1 AND lower(regexp_replace(replace(replace(trim(name), 'ё', 'е'), 'Ё', 'Е'), '\s+', ' ', 'g')) = ANY($3)
          ORDER BY 3",
    )
    .bind(ctx.org_id)
    .bind(phones)
    .bind(names)
    .fetch_all(tx)
    .await?;
    let mut existing = ExistingClients::default();
    for (kind, key, client) in found {
        if kind == "phone" {
            existing.by_phone.insert(key, client);
        } else {
            existing.by_name.insert(key, client);
        }
    }
    Ok(existing)
}

/// Карточка черновика [id] в статусе [status]: счётчики, проблемные строки и превью готовых.
fn block(
    id: RawUuid,
    stored: &StoredImportDraft,
    status: AssistantDraftStatus,
) -> AssistantBlockImportDraft {
    let rows = &stored.rows;
    let count = |filter: &dyn Fn(&AssistantImportRow) -> bool| {
        i32::try_from(rows.iter().filter(|it| filter(it)).count()).unwrap_or(i32::MAX)
    };
    let is = |status: AssistantImportRowStatus| move |it: &AssistantImportRow| it.status == status;
    let ready = |it: &AssistantImportRow| it.status == AssistantImportRowStatus::Ready;
    AssistantBlockImportDraft {
        draft_id: id,
        status,
        counts: AssistantImportCounts {
            total: count(&|_| true),
            ready: count(&ready),
            exists: count(&is(AssistantImportRowStatus::Exists)),
            duplicate_in_file: count(&is(AssistantImportRowStatus::DuplicateInFile)),
            possible_duplicate: count(&is(AssistantImportRowStatus::PossibleDuplicate)),
            error: count(&is(AssistantImportRowStatus::Error)),
            warnings: count(&|it| ready(it) && !it.warnings.is_empty()),
        },
        problems: rows
            .iter()
            .filter(|it| !ready(it) || !it.warnings.is_empty())
            .take(PROBLEM_ROWS)
            .cloned()
            .collect(),
        preview: rows
            .iter()
            .filter(|it| ready(it))
            .take(PREVIEW_ROWS)
            .cloned()
            .collect(),
        custom_field_labels: stored.custom_field_labels.clone(),
    }
}

/// Сводка для модели: счётчики, коды ошибок с номерами строк и имена без пола.
fn summary(
    block: &AssistantBlockImportDraft,
    rows: &[AssistantImportRow],
    parsed: &ParsedImport,
) -> String {
    let mut errors: IndexMap<String, Vec<i32>> = IndexMap::new();
    for row in rows
        .iter()
        .filter(|it| it.status == AssistantImportRowStatus::Error)
    {
        let code = row.error.map_or_else(
            || "null".to_owned(),
            |error| match serde_json::to_value(error) {
                Ok(Value::String(name)) => name.to_uppercase(),
                _ => String::new(),
            },
        );
        let field = row
            .error_field
            .as_ref()
            .map(|field| format!(":{field}"))
            .unwrap_or_default();
        let list = errors.entry(format!("{code}{field}")).or_default();
        if list.len() < ERROR_ROWS {
            list.push(row.row);
        }
    }
    let possible: Vec<i32> = rows
        .iter()
        .filter(|it| it.status == AssistantImportRowStatus::PossibleDuplicate)
        .map(|it| it.row)
        .take(ERROR_ROWS)
        .collect();
    json!({
        "draftId": block.draft_id.to_string(),
        "counts": block.counts,
        "errors": errors,
        "possibleDuplicateRows": possible,
        "uncertainCells": parsed.uncertain_cells,
        "namesWithoutGender": parsed.names_without_gender,
        "note": "The server displays the import card. Nothing is created until the user confirms it in a later message.",
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_draft_reads_kotlin_json() {
        let kotlin = r#"{"rows":[{"row":2,"sheet":"","line":2,"status":"error","error":"name_required"}],"clientIds":{"3":"0195f1a0-0000-7000-8000-000000000001"},"possibleDuplicates":"skip"}"#;
        let stored: StoredImportDraft = serde_json::from_str(kotlin).unwrap();
        assert_eq!(stored.client_ids.keys().copied().collect::<Vec<_>>(), [3]);
        assert!(stored.include_duplicate_rows.is_empty());
        let written = serde_json::to_value(&stored).unwrap();
        assert_eq!(
            written["clientIds"]["3"],
            "0195f1a0-0000-7000-8000-000000000001"
        );
        assert!(written.get("customFieldLabels").is_none());
    }

    #[test]
    fn summary_groups_errors_like_kotlin() {
        let row = |n: i32, status, error, field: Option<&str>| AssistantImportRow {
            row: n,
            sheet: None,
            photo: None,
            line: n,
            status,
            name: None,
            client: None,
            error,
            error_field: field.map(str::to_owned),
            warnings: Vec::new(),
            uncertain_fields: Vec::new(),
            existing_client_id: None,
        };
        use api::generated::models::AssistantImportRowError::*;
        let rows = vec![
            row(
                2,
                AssistantImportRowStatus::Error,
                Some(InvalidContact),
                Some("PHONE"),
            ),
            row(3, AssistantImportRowStatus::Error, Some(NameRequired), None),
            row(
                4,
                AssistantImportRowStatus::Error,
                Some(InvalidContact),
                Some("PHONE"),
            ),
            row(5, AssistantImportRowStatus::PossibleDuplicate, None, None),
        ];
        let stored = StoredImportDraft {
            rows: rows.clone(),
            client_ids: IndexMap::new(),
            possible_duplicates: PossibleDuplicates::Skip,
            include_duplicate_rows: Vec::new(),
            custom_field_labels: IndexMap::new(),
        };
        let block = block(RawUuid(Uuid::nil()), &stored, AssistantDraftStatus::Pending);
        assert_eq!(block.counts.error, 3);
        assert_eq!(block.problems.len(), 4);
        let parsed = ParsedImport {
            candidates: Vec::new(),
            names_without_gender: vec!["Ян".into()],
            uncertain_cells: 1,
        };
        assert_eq!(
            summary(&block, &rows, &parsed),
            r#"{"draftId":"00000000-0000-0000-0000-000000000000","counts":{"total":4,"ready":0,"exists":0,"duplicateInFile":0,"possibleDuplicate":1,"error":3,"warnings":0},"errors":{"INVALID_CONTACT:PHONE":[2,4],"NAME_REQUIRED":[3]},"possibleDuplicateRows":[5],"uncertainCells":1,"namesWithoutGender":["Ян"],"note":"The server displays the import card. Nothing is created until the user confirms it in a later message."}"#
        );
    }
}
