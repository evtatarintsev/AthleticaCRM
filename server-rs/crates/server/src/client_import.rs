//! Импорт клиентов из CSV — реализация `ClientImportApi` (аналоги `routes/ClientImportRoutes.kt` и
//! `usecases/clients/import/ImportClientsCommit.kt`).
//!
//! Файл загружается заранее через `POST /api/upload`; здесь — превью ([`read::client_import`]) и применение
//! маппинга колонок. Строка с ошибкой не мешает остальным: каждая пишется в своей точке сохранения. Тексты ошибок
//! маппинга и строк — русские при любом языке, как в Kotlin.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use api::generated::client_import::{ClientImportApi, client_import_routes};
use api::generated::models::{
    ClientImportCommitRequest, ClientImportCommitResponse,
    ClientImportCommitResponseCreatedLeadSource, ClientImportCommitResponseRowResult,
    ClientImportCommitResponseStatus, ClientImportParseRequest, ClientImportParseResponse,
    ColumnMapping, ImportTarget, LeadSourceAction,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::{CustomFieldDefinition, CustomFieldValue, values_for_creation};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, LeadSourceId, UploadId};
use athletica_core::permissions::UserPermission;
use athletica_core::values::{CustomFieldKey, kotlin_trim};
use axum::Router;
use domain::client_import::{
    Parsed, parse_date, parse_decimal, parse_gender, parse_money, parse_name,
};
use domain::clients::{ActiveClient, CLIENT_CUSTOM_FIELD_ENTITY_TYPE, ClientFields};
use domain::lead_sources::{self, LeadSource, LeadSourceDescription};
use domain::{custom_fields, ledger};
use i18n::clients::FINANCE_ACCESS_DENIED;
use i18n::refdata::LEAD_SOURCE_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use read::client_import::{CsvTable, parse_csv, preview};
use read::uploads::{UploadRow, upload_by_id};
use sqlx::{Connection, PgConnection};

use crate::state::AppState;

/// Наибольший размер файла импорта — 10 МиБ.
const MAX_CSV_SIZE_BYTES: i64 = 10 * 1024 * 1024;

/// Маршруты раздела над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    client_import_routes(state.clone(), state.clone())
}

impl ClientImportApi for AppState {
    async fn commit(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientImportCommitRequest,
    ) -> Result<ClientImportCommitResponse, AppError> {
        let upload = self.import_upload(&ctx, body.upload_id).await?;
        check_mapping(&ctx, &body.column_mapping)?;
        let table = parse_csv(&self.storage.get_object(&upload.object_key).await?)?;
        let mut tx = self.db.begin().await?;
        let response = commit(
            &ctx,
            &mut tx,
            &body,
            &upload.original_name,
            &table,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn parse(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientImportParseRequest,
    ) -> Result<ClientImportParseResponse, AppError> {
        let upload = self.import_upload(&ctx, body.upload_id).await?;
        athletica_core::ensure!(
            is_csv(&upload),
            "UNSUPPORTED_FORMAT",
            "Поддерживается только CSV"
        );
        let table = parse_csv(&self.storage.get_object(&upload.object_key).await?)?;
        preview(&upload.original_name, table)
    }
}

impl AppState {
    /// Загруженный файл [id] организации [ctx] не больше [`MAX_CSV_SIZE_BYTES`]: нет — `UPLOAD_NOT_FOUND`,
    /// больше — `FILE_TOO_BIG`.
    async fn import_upload(&self, ctx: &EmployeeCtx, id: UploadId) -> Result<UploadRow, AppError> {
        let upload = upload_by_id(ctx, &mut *self.db.acquire().await?, id).await?;
        let upload = athletica_core::ensure_some!(upload, "UPLOAD_NOT_FOUND", "Файл не найден");
        athletica_core::ensure!(
            upload.size_bytes <= MAX_CSV_SIZE_BYTES,
            "FILE_TOO_BIG",
            "Файл превышает 10 МБ"
        );
        Ok(upload)
    }
}

/// CSV ли файл [upload] — по типу содержимого или расширению имени.
fn is_csv(upload: &UploadRow) -> bool {
    let content_type = upload.content_type.to_lowercase();
    content_type.starts_with("text/csv")
        || content_type == "application/csv"
        || content_type.starts_with("text/plain")
        || upload.original_name.to_lowercase().ends_with(".csv")
}

/// Проверяет маппинг [mapping] до чтения файла: колонка ФИО есть, встроенное поле назначено не больше одной
/// колонке, колонка баланса — только с правом `CAN_MANAGE_FINANCE`.
fn check_mapping(ctx: &EmployeeCtx, mapping: &[ColumnMapping]) -> Result<(), AppError> {
    let count = |code: &str| {
        mapping
            .iter()
            .filter(|it| duplicate_code(&it.target) == Some(code))
            .count()
    };
    athletica_core::ensure!(
        count(NAME_DUPLICATED) > 0,
        "MAPPING_NAME_MISSING",
        "Не выбрана колонка с ФИО"
    );
    for code in [
        NAME_DUPLICATED,
        "MAPPING_BIRTHDAY_DUPLICATED",
        "MAPPING_GENDER_DUPLICATED",
        "MAPPING_LEAD_SOURCE_DUPLICATED",
        BALANCE_DUPLICATED,
    ] {
        athletica_core::ensure!(
            count(code) <= 1,
            code,
            "В маппинге несколько колонок ссылаются на одно поле"
        );
    }
    if count(BALANCE_DUPLICATED) > 0 {
        athletica_core::ensure!(
            ctx.has_permission(UserPermission::CanManageFinance),
            "PERMISSION_DENIED",
            FINANCE_ACCESS_DENIED.get(ctx.lang)
        );
    }
    Ok(())
}

/// Код ошибки повтора колонки ФИО.
const NAME_DUPLICATED: &str = "MAPPING_NAME_DUPLICATED";

/// Код ошибки повтора колонки баланса.
const BALANCE_DUPLICATED: &str = "MAPPING_BALANCE_DUPLICATED";

/// Код ошибки, если встроенное поле [target] назначено нескольким колонкам; кастомное поле и пропуск — `None`.
fn duplicate_code(target: &ImportTarget) -> Option<&'static str> {
    match target {
        ImportTarget::Name(_) => Some(NAME_DUPLICATED),
        ImportTarget::Birthday(_) => Some("MAPPING_BIRTHDAY_DUPLICATED"),
        ImportTarget::Gender(_) => Some("MAPPING_GENDER_DUPLICATED"),
        ImportTarget::LeadSource(_) => Some("MAPPING_LEAD_SOURCE_DUPLICATED"),
        ImportTarget::Balance(_) => Some(BALANCE_DUPLICATED),
        ImportTarget::CustomField(_) | ImportTarget::Skip(_) => None,
    }
}

/// Индексы колонок CSV для каждого назначения маппинга.
#[derive(Debug, Default)]
struct Plan {
    /// Колонка ФИО.
    name: Option<usize>,
    /// Колонка дня рождения.
    birthday: Option<usize>,
    /// Колонка пола.
    gender: Option<usize>,
    /// Колонка источника.
    lead_source: Option<usize>,
    /// Колонка баланса.
    balance: Option<usize>,
    /// Колонки кастомных полей в порядке маппинга; повтор колонки заменяет поле на прежнем месте.
    custom_fields: Vec<(usize, CustomFieldKey)>,
}

/// План импорта по маппингу [mapping] и заголовкам [headers]: колонки нет в файле — `MAPPING_UNKNOWN_COLUMN`;
/// при повторе заголовка берётся последняя колонка.
fn plan(mapping: &[ColumnMapping], headers: &[String]) -> Result<Plan, AppError> {
    let index_of = |column: &str| {
        let index = headers.iter().rposition(|it| it == column);
        Ok::<_, AppError>(athletica_core::ensure_some!(
            index,
            "MAPPING_UNKNOWN_COLUMN",
            format!("Колонка не найдена в CSV: {column}")
        ))
    };
    let mut plan = Plan::default();
    for it in mapping {
        let slot = match &it.target {
            ImportTarget::Skip(_) => continue,
            ImportTarget::Name(_) => &mut plan.name,
            ImportTarget::Birthday(_) => &mut plan.birthday,
            ImportTarget::Gender(_) => &mut plan.gender,
            ImportTarget::LeadSource(_) => &mut plan.lead_source,
            ImportTarget::Balance(_) => &mut plan.balance,
            ImportTarget::CustomField(field) => {
                let index = index_of(&it.source_column)?;
                match plan.custom_fields.iter_mut().find(|(i, _)| *i == index) {
                    Some(existing) => existing.1 = field.key.clone(),
                    None => plan.custom_fields.push((index, field.key.clone())),
                }
                continue;
            }
        };
        *slot = Some(index_of(&it.source_column)?);
    }
    Ok(plan)
}

/// Импортирует строки таблицы [table] из файла [original_name] по запросу [request] в транзакции [tx]:
/// источники `create_new` создаются (кроме `dryRun`), каждая строка — клиент с корректировкой баланса или ошибки
/// строки. Источник `use_existing` не из организации [ctx] — ошибка строки. Момент операции — [now].
async fn commit(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    request: &ClientImportCommitRequest,
    original_name: &str,
    table: &CsvTable,
    now: Timestamp,
) -> Result<ClientImportCommitResponse, AppError> {
    let plan = plan(&request.column_mapping, &table.headers)?;
    let Some(name) = plan.name else {
        return Err(AppError::domain(
            "MAPPING_NAME_MISSING",
            "Не выбрана колонка с ФИО",
        ));
    };
    let mut lead_source_by_name: HashMap<String, LeadSourceId> = lead_sources::all(ctx, tx)
        .await?
        .iter()
        .map(|it| (it.name().to_owned(), it.id()))
        .collect();
    let definitions = custom_fields::all(ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
    let created = if request.dry_run {
        Vec::new()
    } else {
        create_lead_sources(ctx, tx, request, &lead_source_by_name).await?
    };
    lead_source_by_name.extend(created.iter().map(|it| (it.name().to_owned(), it.id())));
    let known_lead_sources = lead_source_by_name.values().copied().collect();
    let lead_sources = request
        .lead_source_mapping
        .iter()
        .filter_map(|(value, action)| {
            let id = match action {
                LeadSourceAction::UseExisting(it) => Some(it.id),
                LeadSourceAction::CreateNew(it) => {
                    lead_source_by_name.get(it.name.as_str()).copied()
                }
                LeadSourceAction::Skip(_) => None,
            };
            id.map(|id| (value.clone(), id))
        })
        .collect();
    let import = Import {
        request,
        name,
        plan,
        definitions,
        lead_sources,
        known_lead_sources,
        note: format!(
            "Импорт CSV {original_name} от {}",
            now.to_zoned(TimeZone::UTC).date()
        ),
        today: domain::org::today(ctx, tx, now).await?,
        now,
    };
    let mut rows = Vec::with_capacity(table.rows.len());
    for (index, row) in table.rows.iter().enumerate() {
        rows.push(import.row(ctx, tx, index + 1, row).await?);
    }
    let count = |status| rows.iter().filter(|it| it.status == status).count();
    let count = |status| i32::try_from(count(status)).unwrap_or(i32::MAX);
    Ok(ClientImportCommitResponse {
        total_rows: i32::try_from(table.rows.len()).unwrap_or(i32::MAX),
        imported: count(ClientImportCommitResponseStatus::Ok),
        skipped: count(ClientImportCommitResponseStatus::Error),
        rows,
        created_lead_sources: created
            .iter()
            .map(|it| ClientImportCommitResponseCreatedLeadSource {
                id: it.id(),
                name: it.name().to_owned(),
            })
            .collect(),
    })
}

/// Создаёт источники `create_new` маппинга [request], названий которых нет среди [existing]; повторы — один раз.
async fn create_lead_sources(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    request: &ClientImportCommitRequest,
    existing: &HashMap<String, LeadSourceId>,
) -> Result<Vec<LeadSource>, AppError> {
    let mut created: Vec<LeadSource> = Vec::new();
    for action in request.lead_source_mapping.values() {
        let LeadSourceAction::CreateNew(it) = action else {
            continue;
        };
        let name = it.name.as_str();
        if existing.contains_key(name) || created.iter().any(|it| it.name() == name) {
            continue;
        }
        let description = LeadSourceDescription::parse("", ctx.lang)?;
        let lead_source = LeadSource::new(LeadSourceId::generate(), it.name.clone(), description);
        lead_source.save(ctx, tx).await?;
        created.push(lead_source);
    }
    Ok(created)
}

/// Готовый к исполнению импорт.
struct Import<'a> {
    /// Запрос импорта.
    request: &'a ClientImportCommitRequest,
    /// Колонка ФИО.
    name: usize,
    /// Колонки назначений.
    plan: Plan,
    /// Определения кастомных полей клиента.
    definitions: Vec<CustomFieldDefinition>,
    /// Источник по значению ячейки.
    lead_sources: HashMap<String, LeadSourceId>,
    /// Источники организации: `use_existing` с другим идентификатором — ошибка строки.
    known_lead_sources: HashSet<LeadSourceId>,
    /// Комментарий корректировки баланса.
    note: String,
    /// Дата корректировки — сегодня организации.
    today: Date,
    /// Момент операции.
    now: Timestamp,
}

impl Import<'_> {
    /// Результат строки [number] со значениями [row]: ошибки разбора или клиент (кроме `dryRun`).
    async fn row(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        number: usize,
        row: &[Option<String>],
    ) -> Result<ClientImportCommitResponseRowResult, AppError> {
        let request = self.request;
        let plan = &self.plan;
        let cell = |index: usize| row[index].as_deref();
        let mut errors = Vec::new();
        let name = parse_name(cell(self.name)).map_err(|_| errors.push("Пустое имя".to_owned()));
        let birthday = plan.birthday.and_then(|it| {
            let parsed = parse_date(cell(it), request.date_format.as_deref());
            noted(parsed, &mut errors, "Не удалось распознать дату", cell(it))
        });
        let gender = plan
            .gender
            .and_then(|it| {
                let parsed = parse_gender(cell(it), |raw| request.gender_mapping.get(raw).copied());
                noted(parsed, &mut errors, "Неизвестное значение пола", cell(it))
            })
            .unwrap_or(request.default_gender);
        let lead_source_id = plan.lead_source.and_then(|it| {
            let raw = kotlin_trim(cell(it).unwrap_or_default());
            (!raw.is_empty())
                .then(|| self.lead_sources.get(raw).copied())
                .flatten()
        });
        if lead_source_id.is_some_and(|it| !self.known_lead_sources.contains(&it)) {
            errors.push(LEAD_SOURCE_NOT_FOUND.get(ctx.lang).to_owned());
        }
        let balance = plan.balance.and_then(|it| {
            let parsed = parse_money(cell(it), ctx.currency);
            noted(
                parsed,
                &mut errors,
                "Не удалось распознать баланс",
                cell(it),
            )
        });
        let custom_fields = self.custom_fields(row, &mut errors)?;
        let result = |status, errors| ClientImportCommitResponseRowResult {
            row_number: i32::try_from(number).unwrap_or(i32::MAX),
            status,
            errors,
        };
        let Ok(name) = name else {
            return Ok(result(ClientImportCommitResponseStatus::Error, errors));
        };
        if !errors.is_empty() {
            return Ok(result(ClientImportCommitResponseStatus::Error, errors));
        }
        if request.dry_run {
            return Ok(result(ClientImportCommitResponseStatus::Ok, Vec::new()));
        }
        let fields = ClientFields {
            name,
            avatar_id: None,
            birthday,
            gender,
            lead_source_id,
            custom_fields,
        };
        let mut savepoint = tx.begin().await?;
        let created = async {
            let client =
                ActiveClient::create(ctx, &mut savepoint, ClientId::generate(), fields).await?;
            if let Some(balance) = balance.filter(|it| !it.is_zero()) {
                ledger::adjust(
                    ctx,
                    &mut savepoint,
                    &client,
                    balance,
                    &self.note,
                    self.today,
                    self.now,
                )
                .await?;
            }
            Ok::<_, AppError>(())
        }
        .await;
        match created {
            Ok(()) => {
                savepoint.commit().await?;
                Ok(result(ClientImportCommitResponseStatus::Ok, Vec::new()))
            }
            Err(AppError::Domain { message, .. }) => {
                savepoint.rollback().await?;
                Ok(result(
                    ClientImportCommitResponseStatus::Error,
                    vec![message],
                ))
            }
            Err(err) => Err(err),
        }
    }

    /// Значения кастомных полей строки [row]; ошибки значений и проверки по определениям — в [errors].
    fn custom_fields(
        &self,
        row: &[Option<String>],
        errors: &mut Vec<String>,
    ) -> Result<Vec<CustomFieldValue>, AppError> {
        let mut values = Vec::new();
        for (index, key) in &self.plan.custom_fields {
            let Some(raw) = row[*index]
                .as_deref()
                .map(kotlin_trim)
                .filter(|it| !it.is_empty())
            else {
                continue;
            };
            let Some(definition) = self
                .definitions
                .iter()
                .find(|it| it.common().field_key == *key)
            else {
                errors.push(format!("Неизвестное кастомное поле: {key}"));
                continue;
            };
            values.extend(custom_value(definition, raw, errors));
        }
        match values_for_creation(&self.definitions, values) {
            Ok(values) => Ok(values),
            Err(err @ AppError::Domain { .. }) => {
                errors.push(err.to_string());
                Ok(Vec::new())
            }
            Err(err) => Err(err),
        }
    }
}

/// Значение [parsed]; ошибка — запись «[message]: исходное значение [raw]» в [errors] и `None`.
fn noted<T>(
    parsed: Parsed<Option<T>>,
    errors: &mut Vec<String>,
    message: &str,
    raw: Option<&str>,
) -> Option<T> {
    parsed
        .map_err(|_| errors.push(format!("{message}: {}", raw.unwrap_or("null"))))
        .ok()
        .flatten()
}

/// Значение поля [definition] из непустой ячейки [raw]; нераспознанное число или дата — ошибка в [errors].
fn custom_value(
    definition: &CustomFieldDefinition,
    raw: &str,
    errors: &mut Vec<String>,
) -> Option<CustomFieldValue> {
    let field_key = definition.common().field_key.clone();
    match definition {
        CustomFieldDefinition::Text { .. }
        | CustomFieldDefinition::Phone { .. }
        | CustomFieldDefinition::Email { .. }
        | CustomFieldDefinition::Url { .. } => Some(CustomFieldValue::Text {
            field_key,
            value: raw.to_owned(),
        }),
        CustomFieldDefinition::Number { .. } => match parse_decimal(Some(raw)) {
            Ok(value) => value.map(|value| CustomFieldValue::Number { field_key, value }),
            Err(_) => {
                errors.push(format!("Не удалось распознать число для поля {field_key}"));
                None
            }
        },
        CustomFieldDefinition::Date { .. } => match parse_date(Some(raw), None) {
            Ok(value) => value.map(|value| CustomFieldValue::Date { field_key, value }),
            Err(_) => {
                errors.push(format!("Не удалось распознать дату для поля {field_key}"));
                None
            }
        },
        CustomFieldDefinition::Bool { .. } => Some(CustomFieldValue::Bool {
            field_key,
            value: matches!(
                kotlin_trim(raw).to_lowercase().as_str(),
                "1" | "true" | "да" | "yes" | "y" | "+"
            ),
        }),
        CustomFieldDefinition::Select { options, .. } => Some(CustomFieldValue::Select {
            field_key,
            value: options
                .iter()
                .find(|it| it.to_lowercase() == raw.to_lowercase())
                .cloned()
                .unwrap_or_else(|| raw.to_owned()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use athletica_core::testing::TestDb;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use rust_decimal::Decimal;
    use serde_json::{Value, json};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Контекст сотрудника с правом управления финансами, записанного в базу (на него ссылаются проводки).
    async fn finance_ctx(db: &TestDb) -> EmployeeCtx {
        let mut ctx = db.ctx().await.unwrap();
        ctx.employee.permissions.granted = HashSet::from([UserPermission::CanManageFinance]);
        db.insert_employee(&ctx).await.unwrap();
        ctx
    }

    /// Запрос импорта из JSON, как его присылает фронтенд.
    fn request(value: Value) -> ClientImportCommitRequest {
        let mut value = value;
        value["uploadId"] = json!(UploadId::generate());
        serde_json::from_value(value).unwrap()
    }

    /// Импорт CSV [csv] по запросу [request] так же, как `commit`, но без хранилища.
    async fn import(
        db: &TestDb,
        ctx: &EmployeeCtx,
        request: &ClientImportCommitRequest,
        csv: &str,
    ) -> Result<ClientImportCommitResponse, AppError> {
        check_mapping(ctx, &request.column_mapping)?;
        let table = parse_csv(csv.as_bytes())?;
        let mut tx = db.pool.begin().await?;
        let now = "2026-03-01T10:00:00Z".parse().unwrap();
        let response = commit(ctx, &mut tx, request, "clients.csv", &table, now).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn client_count(db: &TestDb, ctx: &EmployeeCtx) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM clients WHERE org_id = $1")
            .bind(ctx.org_id)
            .fetch_one(&db.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let config = Config::from_lookup(|_| None).unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let app = crate::app(Arc::new(AppState::new(&config, db).unwrap()));
        for path in ["/api/clients/import/commit", "/api/clients/import/parse"] {
            let request = Request::builder()
                .method(Method::POST)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let status = app.clone().oneshot(request).await.unwrap().status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    #[test]
    fn mapping_is_checked_before_reading_file() {
        let ctx = athletica_core::testing::employee_ctx(athletica_core::ids::OrgId::generate());
        let mapping =
            |targets: Value| -> Vec<ColumnMapping> { serde_json::from_value(targets).unwrap() };
        let code = |targets: Value| {
            check_mapping(&ctx, &mapping(targets))
                .unwrap_err()
                .code()
                .to_owned()
        };
        assert_eq!(code(json!([])), "MAPPING_NAME_MISSING");
        assert_eq!(
            code(json!([
                { "sourceColumn": "a", "target": { "type": "name" } },
                { "sourceColumn": "b", "target": { "type": "gender" } },
                { "sourceColumn": "c", "target": { "type": "gender" } },
            ])),
            "MAPPING_GENDER_DUPLICATED"
        );
        assert_eq!(
            code(json!([
                { "sourceColumn": "a", "target": { "type": "name" } },
                { "sourceColumn": "b", "target": { "type": "balance" } },
            ])),
            "PERMISSION_DENIED"
        );
        let unknown = plan(
            &mapping(json!([{ "sourceColumn": "ФИО", "target": { "type": "name" } }])),
            &["Имя".to_owned()],
        );
        assert_eq!(
            unknown.unwrap_err().to_string(),
            "MAPPING_UNKNOWN_COLUMN: Колонка не найдена в CSV: ФИО"
        );
    }

    #[test]
    fn csv_upload_is_recognized_by_type_or_extension() {
        let upload = |content_type: &str, name: &str| UploadRow {
            id: UploadId::generate(),
            object_key: "k".into(),
            original_name: name.into(),
            content_type: content_type.into(),
            size_bytes: 1,
        };
        assert!(is_csv(&upload("text/csv; charset=utf-8", "a")));
        assert!(is_csv(&upload("TEXT/PLAIN", "a")));
        assert!(is_csv(&upload("application/octet-stream", "Клиенты.CSV")));
        assert!(!is_csv(&upload("application/vnd.ms-excel", "a.xlsx")));
    }

    #[tokio::test]
    async fn option_outside_list_is_rejected_on_create_and_in_both_import_modes() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let definition: CustomFieldDefinition = serde_json::from_value(json!({
            "fieldType": "select", "fieldKey": "sport", "label": "Спорт", "options": ["Йога"],
        }))
        .unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        custom_fields::save_all(
            &ctx,
            &mut tx,
            CLIENT_CUSTOM_FIELD_ENTITY_TYPE,
            &[definition],
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let fields: ClientFields = ClientFields {
            name: "Иван".to_owned().try_into().unwrap(),
            avatar_id: None,
            birthday: None,
            gender: athletica_core::enums::Gender::Male,
            lead_source_id: None,
            custom_fields: vec![
                serde_json::from_value(
                    json!({ "type": "select", "fieldKey": "sport", "value": "Танцы" }),
                )
                .unwrap(),
            ],
        };
        let mut tx = db.pool.begin().await.unwrap();
        let created = ActiveClient::create(&ctx, &mut tx, ClientId::generate(), fields).await;
        let code = created.unwrap_err().code().to_owned();
        assert_eq!(code, "CUSTOM_FIELD_INVALID_OPTION");
        drop(tx);

        for dry_run in [true, false] {
            let request = request(json!({
                "columnMapping": [
                    { "sourceColumn": "ФИО", "target": { "type": "name" } },
                    { "sourceColumn": "Спорт", "target": { "type": "custom_field", "key": "sport" } },
                ],
                "defaultGender": "MALE",
                "dryRun": dry_run,
            }));
            let result = import(&db, &ctx, &request, "ФИО;Спорт\nИван;Танцы\n")
                .await
                .unwrap();
            assert_eq!(result.imported, 0);
            let errors = &result.rows[0].errors;
            assert_eq!(errors.len(), 1);
            assert!(errors[0].starts_with(&format!("{code}: ")), "{errors:?}");
        }
        assert_eq!(client_count(&db, &ctx).await, 0);
    }

    #[tokio::test]
    async fn dry_run_writes_nothing() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Дата рождения", "target": { "type": "birthday" } },
            ],
            "defaultGender": "MALE",
            "leadSourceMapping": { "Сайт": { "type": "create_new", "name": "Сайт" } },
            "dryRun": true,
        }));
        let csv = "ФИО;Дата рождения\nИванов Иван;15.11.2019\nПетров Пётр;\n";
        let result = import(&db, &ctx, &request, csv).await.unwrap();
        assert_eq!(
            (result.total_rows, result.imported, result.skipped),
            (2, 2, 0)
        );
        assert!(result.created_lead_sources.is_empty());
        assert_eq!(client_count(&db, &ctx).await, 0);
        let lead_sources: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lead_sources")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(lead_sources, 0);
    }

    #[tokio::test]
    async fn creates_clients_with_balance_adjustments() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Баланс", "target": { "type": "balance" } },
                { "sourceColumn": "Дата", "target": { "type": "birthday" } },
            ],
            "defaultGender": "FEMALE",
            "dryRun": false,
        }));
        let csv =
            "ФИО;Баланс;Дата\nИванов;3056.00;15.11.2019\nПетров;-266.00;\nСидоров;;\nКозлов;0;\n";
        let result = import(&db, &ctx, &request, csv).await.unwrap();
        assert_eq!(result.imported, 4, "{result:?}");

        let advance = |name: &'static str| {
            let pool = db.pool.clone();
            async move {
                sqlx::query_as::<_, (Decimal, String, String)>(
                    "SELECT -p.amount, t.kind, t.comment
                     FROM ledger_postings p
                     JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'advance'
                     JOIN ledger_transactions t ON t.id = p.transaction_id
                     JOIN clients c ON c.id = a.client_id
                     WHERE c.name = $1",
                )
                .bind(name)
                .fetch_all(&pool)
                .await
                .unwrap()
            }
        };
        let ivanov = advance("Иванов").await;
        assert_eq!(ivanov.len(), 1);
        assert_eq!(ivanov[0].0, Decimal::new(305_600, 2));
        assert_eq!(ivanov[0].1, "adjustment");
        assert!(
            ivanov[0].2.starts_with("Импорт CSV clients.csv от "),
            "{}",
            ivanov[0].2
        );
        assert_eq!(advance("Петров").await[0].0, Decimal::new(-26_600, 2));
        assert!(advance("Сидоров").await.is_empty());
        assert!(advance("Козлов").await.is_empty());

        let (gender, birthday): (String, Option<String>) = sqlx::query_as(
            "SELECT gender::text, birthday::text FROM clients WHERE name = 'Иванов'",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(
            (gender.as_str(), birthday.as_deref()),
            ("FEMALE", Some("2019-11-15"))
        );
        let audit: Vec<Value> = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE action_type = 'balance_adjust' ORDER BY id",
        )
        .fetch_all(&db.pool)
        .await
        .unwrap();
        assert_eq!(audit.len(), 2);
        assert_eq!(audit[0]["amount"], 305_600);
        assert_eq!(audit[0]["currency"], "RUB");
    }

    #[tokio::test]
    async fn balance_column_without_finance_permission_rejects_whole_import() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Баланс", "target": { "type": "balance" } },
            ],
            "defaultGender": "MALE",
            "dryRun": false,
        }));
        let error = import(&db, &ctx, &request, "ФИО;Баланс\nИванов;3056.00")
            .await
            .unwrap_err();
        assert_eq!(error.code(), "PERMISSION_DENIED");
        assert_eq!(client_count(&db, &ctx).await, 0);
    }

    #[tokio::test]
    async fn invalid_rows_get_errors_and_others_are_imported() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let other = db.ctx().await.unwrap();
        let foreign = LeadSource::new(
            LeadSourceId::generate(),
            "Соседи".to_owned().try_into().unwrap(),
            LeadSourceDescription::parse("", other.lang).unwrap(),
        );
        let mut tx = db.pool.begin().await.unwrap();
        foreign.save(&other, &mut tx).await.unwrap();
        tx.commit().await.unwrap();
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Дата", "target": { "type": "birthday" } },
                { "sourceColumn": "Пол", "target": { "type": "gender" } },
                { "sourceColumn": "Баланс", "target": { "type": "balance" } },
                { "sourceColumn": "Источник", "target": { "type": "lead_source" } },
            ],
            "defaultGender": "MALE",
            "genderMapping": { "Ж": "FEMALE" },
            "leadSourceMapping": {
                "Нет такого": { "type": "use_existing", "id": LeadSourceId::generate() },
                "Соседи": { "type": "use_existing", "id": foreign.id() },
            },
            "dryRun": false,
        }));
        let csv = "ФИО;Дата;Пол;Баланс;Источник\n\n \n Без ошибок ;;Ж;;\nОшибки;31.02.2020;?;1,005;\nНет источника;;;;Нет такого\nЧужой источник;;;;Соседи\nМиллиардер;;;10000000000000000;\nПоследний;;;;\n";
        let result = import(&db, &ctx, &request, csv).await.unwrap();
        let rows: Vec<_> = result
            .rows
            .iter()
            .map(|it| (it.row_number, it.status, it.errors.clone()))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    1,
                    ClientImportCommitResponseStatus::Error,
                    vec!["Пустое имя".to_owned()]
                ),
                (2, ClientImportCommitResponseStatus::Ok, vec![]),
                (
                    3,
                    ClientImportCommitResponseStatus::Error,
                    vec![
                        "Не удалось распознать дату: 31.02.2020".to_owned(),
                        "Неизвестное значение пола: ?".to_owned(),
                        "Не удалось распознать баланс: 1,005".to_owned(),
                    ]
                ),
                (
                    4,
                    ClientImportCommitResponseStatus::Error,
                    vec!["Источник не найден".to_owned()]
                ),
                (
                    5,
                    ClientImportCommitResponseStatus::Error,
                    vec!["Источник не найден".to_owned()]
                ),
                (
                    6,
                    ClientImportCommitResponseStatus::Error,
                    vec!["Операция нарушает правила главной книги".to_owned()]
                ),
                (7, ClientImportCommitResponseStatus::Ok, vec![]),
            ]
        );
        assert_eq!(
            (result.total_rows, result.imported, result.skipped),
            (7, 2, 5)
        );
        let names: Vec<(String, String)> =
            sqlx::query_as("SELECT name, gender::text FROM clients ORDER BY name")
                .fetch_all(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            names,
            [
                ("Без ошибок".to_owned(), "FEMALE".to_owned()),
                ("Последний".to_owned(), "MALE".to_owned())
            ]
        );
    }

    #[tokio::test]
    async fn create_new_lead_source_is_created_once_and_linked() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Источник", "target": { "type": "lead_source" } },
            ],
            "defaultGender": "MALE",
            "leadSourceMapping": {
                "Инстаграм": { "type": "create_new", "name": "Инстаграм" },
                "insta": { "type": "create_new", "name": " Инстаграм " },
                "Прочее": { "type": "skip" },
            },
            "dryRun": false,
        }));
        let csv = "ФИО;Источник\nИванов;Инстаграм\nПетров; insta \nСидоров;Прочее\n";
        let result = import(&db, &ctx, &request, csv).await.unwrap();
        assert_eq!(result.imported, 3);
        assert_eq!(result.created_lead_sources.len(), 1);
        assert_eq!(result.created_lead_sources[0].name, "Инстаграм");
        let linked: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM clients WHERE org_id = $1 AND lead_source_id = $2",
        )
        .bind(ctx.org_id)
        .bind(result.created_lead_sources[0].id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(linked, 2);
    }

    #[tokio::test]
    async fn foreign_org_lead_source_is_a_row_error() {
        let db = TestDb::new().await.unwrap();
        let ctx = finance_ctx(&db).await;
        let foreign = db.ctx().await.unwrap();
        let foreign_source = LeadSourceId::generate();
        sqlx::query("INSERT INTO lead_sources (id, org_id, name) VALUES ($1, $2, 'Чужой')")
            .bind(foreign_source)
            .bind(foreign.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let request = request(json!({
            "columnMapping": [
                { "sourceColumn": "ФИО", "target": { "type": "name" } },
                { "sourceColumn": "Источник", "target": { "type": "lead_source" } },
            ],
            "defaultGender": "MALE",
            "leadSourceMapping": { "Сарафан": { "type": "use_existing", "id": foreign_source } },
            "dryRun": false,
        }));
        let result = import(&db, &ctx, &request, "ФИО;Источник\nИванов;Сарафан\n")
            .await
            .unwrap();
        assert_eq!(result.imported, 0);
        assert_eq!(
            result.rows[0].errors,
            vec![LEAD_SOURCE_NOT_FOUND.get(ctx.lang).to_owned()]
        );
        assert_eq!(client_count(&db, &ctx).await, 0);
    }
}
