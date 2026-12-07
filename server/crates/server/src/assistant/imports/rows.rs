//! Применение сопоставления модели ко всем строкам источника (`ImportRows.kt`): ошибка строки становится её
//! статусом и не блокирует остальные; дубли — по нормализованному телефону и ФИО.

use std::collections::{HashMap, HashSet};

use api::generated::models::{
    AssistantClientPayload, AssistantImportRow, AssistantImportRowError, AssistantImportRowStatus,
    AssistantImportWarning, ClientContactInput,
};
use athletica_core::customfields::{CustomFieldDefinition, CustomFieldValue, values_for_creation};
use athletica_core::enums::{ContactType, Gender};
use athletica_core::errors::AppError;
use athletica_core::ids::ClientId;
use athletica_core::time::LocalDate;
use athletica_core::values::{NonBlankName, kotlin_trim};
use domain::client_contacts::PhoneDigits;
use domain::client_import::{parse_date, parse_decimal};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::files::MAX_ROWS;
use super::source::{ImportSource, SourceCell, SourceRow};
use crate::assistant::assistant_error;
use crate::assistant::client_drafts::{is_valid_contact, validate_contacts};

/// Сколько различающихся имён без пола получает модель.
const NAMES_WITHOUT_GENDER: usize = 150;

/// Назначение колонки или исправления. Части ФИО собираются в «Фамилия Имя Отчество».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportTarget {
    /// ФИО целиком.
    Name,
    /// Фамилия.
    LastName,
    /// Имя.
    FirstName,
    /// Отчество.
    MiddleName,
    /// Дата рождения.
    Birthday,
    /// Пол.
    Gender,
    /// Контакт.
    Contact,
    /// Доп. поле.
    CustomField,
    /// Не импортируется.
    Skip,
}

/// Части ФИО по порядку слов.
const NAME_PARTS: [ImportTarget; 3] = [
    ImportTarget::LastName,
    ImportTarget::FirstName,
    ImportTarget::MiddleName,
];

/// Сопоставление колонки [`ImportColumn::index`] с полем клиента.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportColumn {
    /// Номер колонки с нуля.
    pub index: i32,
    /// Назначение.
    pub target: ImportTarget,
    /// Тип контакта для [`ImportTarget::Contact`].
    #[serde(default)]
    pub contact_type: Option<ContactType>,
    /// Подпись контакта словами пользователя, например «мама».
    #[serde(default)]
    pub contact_label: Option<String>,
    /// Ключ доп. поля для [`ImportTarget::CustomField`].
    #[serde(default)]
    pub field_key: Option<String>,
}

/// Исправление пользователя: значение поля [`ImportRowFix::target`] строки [`ImportRowFix::row`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRowFix {
    /// Номер строки (`row` образца).
    pub row: i32,
    /// Поле.
    pub target: ImportTarget,
    /// Значение.
    pub value: String,
    /// Тип контакта.
    #[serde(default)]
    pub contact_type: Option<ContactType>,
    /// Ключ доп. поля.
    #[serde(default)]
    pub field_key: Option<String>,
    /// Колонка контакта, значение которой заменяет исправление; без неё — первая колонка типа
    /// [`ImportRowFix::contact_type`]. Если такой колонки нет, контакт добавляется. Подпись колонки сохраняется.
    #[serde(default)]
    pub index: Option<i32>,
}

/// Решение о строках, совпавших с клиентом или строкой файла только по ФИО.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PossibleDuplicates {
    /// Пропустить.
    #[default]
    Skip,
    /// Создать все.
    Include,
    /// Создать только строки из `includeDuplicateRows`.
    Rows,
}

/// Аргументы `prepare_import` до проверки; значения строк модель не передаёт.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareImportArgs {
    /// Источник из блока `<import_source>`.
    pub source_id: String,
    /// Лист; обязателен, если листов несколько.
    #[serde(default)]
    pub sheet: Option<String>,
    /// Номер строки заголовка (`row` из образца); `0` — заголовка нет.
    pub header_row: i32,
    /// Сопоставление колонок.
    pub columns: Vec<ImportColumn>,
    /// Формат даты Java, например `dd.MM.yyyy`; иначе — распространённые форматы.
    #[serde(default)]
    pub date_format: Option<String>,
    /// Пол по значению колонки пола.
    #[serde(default)]
    pub gender_values: IndexMap<String, Gender>,
    /// Пол по имени.
    #[serde(default)]
    pub gender_by_first_name: IndexMap<String, Gender>,
    /// Пол по умолчанию, если пользователь его назвал.
    #[serde(default)]
    pub default_gender: Option<Gender>,
    /// Исправления строк.
    #[serde(default)]
    pub row_fixes: Vec<ImportRowFix>,
    /// Исключённые строки.
    #[serde(default)]
    pub exclude_rows: Vec<i32>,
    /// Решение о возможных дублях.
    #[serde(default)]
    pub possible_duplicates: PossibleDuplicates,
    /// Строки, включённые при решении [`PossibleDuplicates::Rows`].
    #[serde(default)]
    pub include_duplicate_rows: Vec<i32>,
}

/// Строка после разбора: [`ImportCandidate::view`] в статусе `ready` или `error`, ключи для поиска дублей.
#[derive(Debug, Clone)]
pub struct ImportCandidate {
    /// Строка карточки.
    pub view: AssistantImportRow,
    /// Нормализованные телефоны.
    pub phones: Vec<String>,
    /// Нормализованное ФИО.
    pub name_key: Option<String>,
}

/// Разобранные строки листа и имена, пол которых не определён ни колонкой, ни картой имён.
#[derive(Debug)]
pub struct ParsedImport {
    /// Строки.
    pub candidates: Vec<ImportCandidate>,
    /// Имена без пола (не больше 150).
    pub names_without_gender: Vec<String>,
    /// Число неуверенных ячеек в строках.
    pub uncertain_cells: usize,
}

/// Найденные в организации клиенты по нормализованному телефону и ФИО.
#[derive(Debug, Default)]
pub struct ExistingClients {
    /// По телефону.
    pub by_phone: HashMap<String, ClientId>,
    /// По ФИО.
    pub by_name: HashMap<String, ClientId>,
}

/// Разбирает строки выбранного листа [source] по [args] и доп. полям [fields].
pub fn parse(
    source: &ImportSource,
    args: &PrepareImportArgs,
    fields: &[CustomFieldDefinition],
) -> Result<ParsedImport, AppError> {
    let sheet = match &args.sheet {
        Some(name) => source
            .sheets
            .iter()
            .find(|sheet| &sheet.name == name)
            .ok_or_else(|| assistant_error("IMPORT_SHEET_UNKNOWN"))?,
        None if source.sheets.len() == 1 => &source.sheets[0],
        None => return Err(assistant_error("IMPORT_SHEET_REQUIRED")),
    };
    let known = |key: &Option<String>| {
        key.as_deref().is_some_and(|key| {
            fields
                .iter()
                .any(|field| field.common().field_key.as_str() == key)
        })
    };
    let invalid = |target: ImportTarget, contact: &Option<ContactType>, key: &Option<String>| {
        (target == ImportTarget::Contact && contact.is_none())
            || (target == ImportTarget::CustomField && !known(key))
    };
    if args
        .columns
        .iter()
        .any(|it| invalid(it.target, &it.contact_type, &it.field_key))
        || args
            .row_fixes
            .iter()
            .any(|it| invalid(it.target, &it.contact_type, &it.field_key))
    {
        return Err(assistant_error("VALIDATION"));
    }
    let header: Option<Vec<Option<&str>>> = sheet
        .rows
        .iter()
        .find(|row| row.n == args.header_row)
        .map(|row| row.cells.iter().map(|cell| cell.value.as_deref()).collect());
    let rows: Vec<&SourceRow> = sheet
        .rows
        .iter()
        .filter(|row| {
            row.n > args.header_row
                && !args.exclude_rows.contains(&row.n)
                && header
                    .as_ref()
                    .is_none_or(|header| !repeats_header(row, header))
        })
        .collect();
    if rows.len() > MAX_ROWS {
        return Err(assistant_error("IMPORT_TOO_MANY_ROWS"));
    }
    let gender_values: HashMap<String, Gender> = args
        .gender_values
        .iter()
        .map(|(value, gender)| (key(value), *gender))
        .collect();
    let by_first_name: HashMap<String, Gender> = args
        .gender_by_first_name
        .iter()
        .map(|(name, gender)| (key(name), *gender))
        .collect();
    let mut without_gender: Vec<String> = Vec::new();
    let mut uncertain_cells = 0;
    let mut candidates = Vec::with_capacity(rows.len());
    for row in rows {
        uncertain_cells += row.cells.iter().filter(|cell| cell.uncertain).count();
        let parser = RowParser {
            row,
            sheet: row.photo.is_none().then(|| sheet.name.clone()),
            args,
            fields,
            gender_values: &gender_values,
            by_first_name: &by_first_name,
            fixes: args
                .row_fixes
                .iter()
                .filter(|fix| fix.row == row.n)
                .collect(),
            uncertain: Vec::new(),
            warnings: Vec::new(),
        };
        let (candidate, name) = parser.candidate();
        if let Some(name) = name
            && !without_gender.contains(&name)
        {
            without_gender.push(name);
        }
        candidates.push(candidate);
    }
    without_gender.truncate(NAMES_WITHOUT_GENDER);
    Ok(ParsedImport {
        candidates,
        names_without_gender: without_gender,
        uncertain_cells,
    })
}

/// Статусы дублей по порядку строк: телефон клиента организации — `exists`, телефон более ранней строки —
/// `duplicate_in_file`, совпадение только по ФИО — `possible_duplicate`, если решение [decision] не включает строку
/// в создание ([included]).
pub fn classify(
    candidates: Vec<ImportCandidate>,
    existing: &ExistingClients,
    decision: PossibleDuplicates,
    included: &HashSet<i32>,
) -> Vec<AssistantImportRow> {
    let mut phones: HashSet<String> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    candidates
        .into_iter()
        .map(|candidate| {
            let view = candidate.view;
            if view.status == AssistantImportRowStatus::Error {
                return view;
            }
            let known = candidate
                .phones
                .iter()
                .find_map(|phone| existing.by_phone.get(phone).copied());
            let name_client = candidate
                .name_key
                .as_ref()
                .and_then(|name| existing.by_name.get(name).copied());
            let same_name = name_client.is_some()
                || candidate
                    .name_key
                    .as_ref()
                    .is_some_and(|name| names.contains(name));
            let result = if let Some(known) = known {
                AssistantImportRow {
                    status: AssistantImportRowStatus::Exists,
                    existing_client_id: Some(known),
                    ..view
                }
            } else if candidate.phones.iter().any(|phone| phones.contains(phone)) {
                AssistantImportRow {
                    status: AssistantImportRowStatus::DuplicateInFile,
                    ..view
                }
            } else if same_name {
                if decision == PossibleDuplicates::Include
                    || (decision == PossibleDuplicates::Rows && included.contains(&view.row))
                {
                    let mut warnings = view.warnings.clone();
                    warnings.push(AssistantImportWarning::PossibleDuplicate);
                    AssistantImportRow {
                        warnings,
                        existing_client_id: name_client,
                        ..view
                    }
                } else {
                    AssistantImportRow {
                        status: AssistantImportRowStatus::PossibleDuplicate,
                        existing_client_id: name_client,
                        ..view
                    }
                }
            } else {
                view
            };
            phones.extend(candidate.phones);
            if let Some(name) = candidate.name_key {
                names.insert(name);
            }
            result
        })
        .collect()
}

/// Строка сохранённого черновика снова становится кандидатом для повторной проверки дублей.
pub fn candidate(row: &AssistantImportRow) -> ImportCandidate {
    let client = row.client.as_ref();
    let view = AssistantImportRow {
        status: if client.is_none() {
            AssistantImportRowStatus::Error
        } else {
            AssistantImportRowStatus::Ready
        },
        warnings: row
            .warnings
            .iter()
            .copied()
            .filter(|it| *it != AssistantImportWarning::PossibleDuplicate)
            .collect(),
        existing_client_id: None,
        ..row.clone()
    };
    ImportCandidate {
        view,
        phones: client.map(|it| phones(&it.contacts)).unwrap_or_default(),
        name_key: client.map(|it| key(&it.name)),
    }
}

/// Нормализованное ФИО или имя: регистр, `ё → е`, пробелы; совпадает с SQL поиска дублей.
pub fn key(name: &str) -> String {
    let replaced = kotlin_trim(name).replace('ё', "е").replace('Ё', "Е");
    let mut collapsed = String::with_capacity(replaced.len());
    let mut space = false;
    for c in replaced.chars() {
        if is_regex_space(c) {
            if !space {
                collapsed.push(' ');
            }
            space = true;
        } else {
            collapsed.push(c);
            space = false;
        }
    }
    collapsed.to_lowercase()
}

/// Символ `\s` регулярных выражений Java и PostgreSQL: пробел, табуляции и переводы строк.
fn is_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

/// Слова [text] без пробелов по краям, разделённые `\s+`, без пустых.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    kotlin_trim(text)
        .split(is_regex_space)
        .filter(|word| !kotlin_trim(word).is_empty())
        .map(str::to_owned)
}

/// Нормализованные телефоны контактов [contacts].
pub fn phones(contacts: &[ClientContactInput]) -> Vec<String> {
    contacts
        .iter()
        .filter(|it| it.r#type == ContactType::Phone)
        .filter_map(|it| PhoneDigits::from(&it.value).map(|digits| digits.as_str().to_owned()))
        .collect()
}

/// Повтор заголовка [header], например на следующем фото журнала: совпадает больше половины его непустых ячеек
/// без учёта регистра, пробелов и знаков, поэтому мелкие расхождения распознавания не мешают.
fn repeats_header(row: &SourceRow, header: &[Option<&str>]) -> bool {
    let keys: Vec<String> = header.iter().map(|value| cell_key(*value)).collect();
    let total = keys.iter().filter(|it| !it.is_empty()).count();
    let same = keys
        .iter()
        .enumerate()
        .filter(|(index, key)| {
            !key.is_empty()
                && cell_key(row.cells.get(*index).and_then(|cell| cell.value.as_deref())) == **key
        })
        .count();
    total > 0 && same * 2 > total
}

/// Текст ячейки для сравнения с заголовком: только буквы и цифры нормализованного [value].
fn cell_key(value: Option<&str>) -> String {
    key(value.unwrap_or_default())
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Имя варианта типа контакта, как в JSON (`PHONE`).
fn contact_type_name(kind: ContactType) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// Ошибка строки: [`RowError::error`] в поле [`RowError::field`]. Не выходит за [`RowParser::candidate`].
struct RowError {
    /// Причина.
    error: AssistantImportRowError,
    /// Поле.
    field: Option<String>,
}

impl RowError {
    /// Ошибка [error] в поле [field].
    fn new(error: AssistantImportRowError, field: Option<&str>) -> Self {
        Self {
            error,
            field: field.map(str::to_owned),
        }
    }
}

/// Разбор одной строки: ошибка становится статусом строки, а не ошибкой вызова.
struct RowParser<'a> {
    /// Строка источника.
    row: &'a SourceRow,
    /// Имя листа для таблиц; у фото — `None`.
    sheet: Option<String>,
    /// Сопоставление.
    args: &'a PrepareImportArgs,
    /// Доп. поля организации.
    fields: &'a [CustomFieldDefinition],
    /// Пол по нормализованному значению колонки.
    gender_values: &'a HashMap<String, Gender>,
    /// Пол по нормализованному имени.
    by_first_name: &'a HashMap<String, Gender>,
    /// Исправления этой строки.
    fixes: Vec<&'a ImportRowFix>,
    /// Поля с неуверенными значениями, по порядку.
    uncertain: Vec<String>,
    /// Предупреждения, по порядку.
    warnings: Vec<AssistantImportWarning>,
}

impl RowParser<'_> {
    /// Кандидат и имя без пола (если пол не дала ни колонка, ни карта имён).
    fn candidate(mut self) -> (ImportCandidate, Option<String>) {
        let words = self.name();
        let name = words.join(" ");
        let base = AssistantImportRow {
            row: self.row.n,
            sheet: self.sheet.clone(),
            photo: self.row.photo,
            line: self.row.line,
            status: AssistantImportRowStatus::Ready,
            name: (!kotlin_trim(&name).is_empty()).then(|| name.clone()),
            client: None,
            error: None,
            error_field: None,
            warnings: Vec::new(),
            uncertain_fields: Vec::new(),
            existing_client_id: None,
        };
        let first_name = self
            .fix(ImportTarget::FirstName)
            .or_else(|| {
                self.cells(ImportTarget::FirstName, |_| true)
                    .first()
                    .and_then(|cell| cell.value.as_deref())
                    .map(|it| kotlin_trim(it).to_owned())
            })
            .or_else(|| words.get(1).cloned())
            .or_else(|| words.first().cloned());
        let (gender, from_default) = self.gender(first_name.as_deref());
        let without_gender = first_name.filter(|_| from_default);
        let view = match self.client(&name, gender) {
            Ok(client) => AssistantImportRow {
                name: Some(client.name.clone()),
                client: Some(client),
                ..base
            },
            Err(err) => AssistantImportRow {
                status: AssistantImportRowStatus::Error,
                error: Some(err.error),
                error_field: err.field,
                ..base
            },
        };
        if !self.uncertain.is_empty() {
            self.push_warning(AssistantImportWarning::Uncertain);
        }
        let view = AssistantImportRow {
            warnings: self.warnings,
            uncertain_fields: self.uncertain,
            ..view
        };
        let phones = view
            .client
            .as_ref()
            .map(|it| phones(&it.contacts))
            .unwrap_or_default();
        let name_key = view.client.as_ref().map(|it| key(&it.name));
        (
            ImportCandidate {
                view,
                phones,
                name_key,
            },
            without_gender,
        )
    }

    /// Клиент строки с именем [name] и полом [gender] — поля по порядку Kotlin: имя, дата рождения, контакты,
    /// доп. поля, пол.
    fn client(
        &mut self,
        name: &str,
        gender: Option<Gender>,
    ) -> Result<AssistantClientPayload, RowError> {
        let client_name = NonBlankName::try_from(name.to_owned())
            .map_err(|_| RowError::new(AssistantImportRowError::NameRequired, None))?;
        let raw_birthday = match self.fix(ImportTarget::Birthday) {
            Some(fix) => Some(fix),
            None => self.value(ImportTarget::Birthday, "birthday"),
        };
        let birthday = self.date(raw_birthday.as_deref(), "birthday")?;
        let contacts = self.contacts()?;
        let custom_fields = self.custom_fields()?;
        let gender = gender.ok_or_else(|| {
            RowError::new(AssistantImportRowError::GenderRequired, Some("gender"))
        })?;
        Ok(AssistantClientPayload {
            name: client_name.as_str().to_owned(),
            gender,
            birthday: birthday.map(LocalDate),
            contacts,
            custom_fields,
            custom_field_labels: IndexMap::new(),
        })
    }

    /// Слова ФИО: колонка целиком или части; исправление части заменяет слово на её месте.
    fn name(&mut self) -> Vec<String> {
        let full = self.cells(ImportTarget::Name, |_| true);
        let parts: Vec<Vec<SourceCell>> = NAME_PARTS
            .iter()
            .map(|target| self.cells(*target, |_| true))
            .collect();
        if full
            .iter()
            .chain(parts.iter().flatten())
            .any(|cell| cell.uncertain)
        {
            self.add_uncertain("name");
        }
        let sources: Vec<String> = if full.iter().any(|cell| {
            cell.value
                .as_deref()
                .is_some_and(|it| !kotlin_trim(it).is_empty())
        }) {
            full.iter().filter_map(|cell| cell.value.clone()).collect()
        } else {
            parts
                .iter()
                .filter_map(|cells| cells.first().and_then(|cell| cell.value.clone()))
                .collect()
        };
        let mut result: Vec<String> = sources.iter().flat_map(|it| words(it)).collect();
        for fix in self.fixes.clone() {
            if fix.target == ImportTarget::Name {
                result = words(&fix.value).collect();
                self.remove_uncertain("name");
            } else if let Some(position) = NAME_PARTS.iter().position(|it| *it == fix.target) {
                while result.len() <= position {
                    result.push(String::new());
                }
                result[position] = kotlin_trim(&fix.value).to_owned();
                self.remove_uncertain("name");
            }
        }
        result.retain(|word| !kotlin_trim(word).is_empty());
        result
    }

    /// Пол: колонка по `genderValues` → карта имён → пол по умолчанию; второе — пол не дала ни колонка, ни
    /// карта.
    fn gender(&mut self, first_name: Option<&str>) -> (Option<Gender>, bool) {
        let raw = match self.fix(ImportTarget::Gender) {
            Some(fix) => Some(fix),
            None => self.value(ImportTarget::Gender, "gender"),
        };
        let from_column = raw.and_then(|raw| {
            let upper = raw.to_uppercase();
            [Gender::Male, Gender::Female]
                .into_iter()
                .find(|gender| {
                    serde_json::to_value(gender).is_ok_and(|name| name == upper.as_str())
                })
                .or_else(|| self.gender_values.get(&key(&raw)).copied())
        });
        let from_name = first_name.and_then(|name| self.by_first_name.get(&key(name)).copied());
        (
            from_column.or(from_name).or(self.args.default_gender),
            from_column.is_none() && from_name.is_none(),
        )
    }

    /// Значение колонки [target]; неуверенная ячейка отмечает поле [field].
    fn value(&mut self, target: ImportTarget, field: &str) -> Option<String> {
        let cell = self.cells(target, |_| true).into_iter().find(|cell| {
            cell.value
                .as_deref()
                .is_some_and(|it| !kotlin_trim(it).is_empty())
        })?;
        if cell.uncertain {
            self.add_uncertain(field);
        }
        cell.value.map(|it| kotlin_trim(&it).to_owned())
    }

    /// Ячейки строки в колонках [target], отобранных [select]; колонка за краем строки — пустая ячейка.
    fn cells(
        &self,
        target: ImportTarget,
        select: impl Fn(&ImportColumn) -> bool,
    ) -> Vec<SourceCell> {
        self.args
            .columns
            .iter()
            .filter(|column| column.target == target && select(column))
            .map(|column| self.cell(column.index))
            .collect()
    }

    /// Ячейка колонки [index]; за краем строки — пустая.
    fn cell(&self, index: i32) -> SourceCell {
        usize::try_from(index)
            .ok()
            .and_then(|index| self.row.cells.get(index))
            .cloned()
            .unwrap_or_default()
    }

    /// Последнее исправление поля [target] этой строки.
    fn fix(&self, target: ImportTarget) -> Option<String> {
        self.fixes
            .iter()
            .rev()
            .find(|fix| fix.target == target)
            .map(|fix| kotlin_trim(&fix.value).to_owned())
    }

    /// Дата в формате пользователя или распространённых форматах; ISO — формат дат-ячеек xlsx. Негодная —
    /// `invalid_date` в поле [field].
    fn date(&self, raw: Option<&str>, field: &str) -> Result<Option<jiff::civil::Date>, RowError> {
        let date = match parse_date(raw, self.args.date_format.as_deref()) {
            Ok(date) => date,
            Err(_) => parse_date(raw, Some("yyyy-MM-dd")).ok().flatten(),
        };
        if date.is_none() && raw.is_some_and(|it| !kotlin_trim(it).is_empty()) {
            return Err(RowError::new(
                AssistantImportRowError::InvalidDate,
                Some(field),
            ));
        }
        Ok(date)
    }

    /// Контакты колонок с разбиением по `,;`; неуверенный контакт выбрасывается с предупреждением. Исправление
    /// заменяет значение одной колонки ([`ImportRowFix::index`]) и сохраняет её подпись.
    fn contacts(&mut self) -> Result<Vec<ClientContactInput>, RowError> {
        let columns: Vec<&ImportColumn> = self
            .args
            .columns
            .iter()
            .filter(|it| it.target == ImportTarget::Contact)
            .collect();
        let fixed: Vec<&ImportRowFix> = self
            .fixes
            .iter()
            .copied()
            .filter(|it| it.target == ImportTarget::Contact)
            .collect();
        let by_column: Vec<(&ImportColumn, &ImportRowFix)> = fixed
            .iter()
            .filter_map(|fix| column(fix, &columns).map(|column| (column, *fix)))
            .collect();
        let mut contacts = Vec::new();
        for column in &columns {
            let label = column
                .contact_label
                .as_deref()
                .map(kotlin_trim)
                .filter(|it| !it.is_empty())
                .map(str::to_owned);
            // как ключ Map Kotlin: равные колонки делят исправление, последнее побеждает
            let fix = by_column
                .iter()
                .rev()
                .find(|(key, _)| *key == *column)
                .map(|(_, fix)| *fix);
            let cell = self.cell(column.index);
            let values = split(fix.map(|it| it.value.as_str()).or(cell.value.as_deref()));
            let kind = match fix {
                Some(fix) => fix.contact_type,
                None if cell.uncertain && !values.is_empty() => {
                    self.push_warning(AssistantImportWarning::ContactDropped);
                    continue;
                }
                None => column.contact_type,
            };
            let Some(kind) = kind else { continue };
            contacts.extend(values.into_iter().map(|value| ClientContactInput {
                r#type: kind,
                value,
                label: label.clone(),
                is_primary: false,
            }));
        }
        for fix in fixed.iter().filter(|fix| column(fix, &columns).is_none()) {
            let Some(kind) = fix.contact_type else {
                continue;
            };
            contacts.extend(
                split(Some(&fix.value))
                    .into_iter()
                    .map(|value| ClientContactInput {
                        r#type: kind,
                        value,
                        label: None,
                        is_primary: false,
                    }),
            );
        }
        if let Some(invalid) = contacts
            .iter()
            .find(|it| !is_valid_contact(it.r#type, &it.value))
        {
            return Err(RowError::new(
                AssistantImportRowError::InvalidContact,
                Some(&contact_type_name(invalid.r#type)),
            ));
        }
        validate_contacts(&contacts)
            .map_err(|_| RowError::new(AssistantImportRowError::InvalidContact, None))
    }

    /// Значения доп. полей по типам определений и проверка обязательных.
    fn custom_fields(&mut self) -> Result<Vec<CustomFieldValue>, RowError> {
        let mut values = Vec::new();
        for field in self.fields {
            let field_key = &field.common().field_key;
            let key = field_key.as_str();
            let fixed = self
                .fixes
                .iter()
                .rev()
                .find(|fix| {
                    fix.target == ImportTarget::CustomField && fix.field_key.as_deref() == Some(key)
                })
                .map(|fix| kotlin_trim(&fix.value).to_owned());
            let raw = match fixed {
                Some(value) => Some(value),
                None => {
                    let cell = self
                        .cells(ImportTarget::CustomField, |it| {
                            it.field_key.as_deref() == Some(key)
                        })
                        .into_iter()
                        .find(|cell| {
                            cell.value
                                .as_deref()
                                .is_some_and(|it| !kotlin_trim(it).is_empty())
                        });
                    if let Some(cell) = &cell
                        && cell.uncertain
                    {
                        self.add_uncertain(key);
                    }
                    cell.and_then(|cell| cell.value)
                        .map(|it| kotlin_trim(&it).to_owned())
                }
            };
            let Some(raw) = raw.filter(|it| !it.is_empty()) else {
                continue;
            };
            let invalid = || RowError::new(AssistantImportRowError::InvalidField, Some(key));
            let field_key = field_key.clone();
            values.push(match field {
                CustomFieldDefinition::Number { .. } => CustomFieldValue::Number {
                    field_key,
                    value: parse_decimal(Some(&raw))
                        .ok()
                        .flatten()
                        .ok_or_else(invalid)?,
                },
                CustomFieldDefinition::Bool { .. } => CustomFieldValue::Bool {
                    field_key,
                    value: boolean(&raw).ok_or_else(invalid)?,
                },
                CustomFieldDefinition::Date { .. } => CustomFieldValue::Date {
                    field_key,
                    value: self.date(Some(&raw), key)?.ok_or_else(invalid)?,
                },
                CustomFieldDefinition::Select { .. } => CustomFieldValue::Select {
                    field_key,
                    value: raw,
                },
                _ => CustomFieldValue::Text {
                    field_key,
                    value: raw,
                },
            });
        }
        if let Some(missing) = self.fields.iter().find(|field| {
            field.common().is_required
                && !values
                    .iter()
                    .any(|value| value.field_key() == &field.common().field_key)
        }) {
            return Err(RowError::new(
                AssistantImportRowError::FieldRequired,
                Some(missing.common().field_key.as_str()),
            ));
        }
        values_for_creation(self.fields, values)
            .map_err(|_| RowError::new(AssistantImportRowError::InvalidField, None))
    }

    /// Отмечает поле [field] неуверенным.
    fn add_uncertain(&mut self, field: &str) {
        if !self.uncertain.iter().any(|it| it == field) {
            self.uncertain.push(field.to_owned());
        }
    }

    /// Снимает отметку неуверенности с поля [field].
    fn remove_uncertain(&mut self, field: &str) {
        self.uncertain.retain(|it| it != field);
    }

    /// Добавляет предупреждение [warning], если его ещё нет.
    fn push_warning(&mut self, warning: AssistantImportWarning) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }
}

/// Колонка контакта, которую заменяет исправление [fix]: по номеру или первая колонка того же типа.
fn column<'a>(fix: &ImportRowFix, columns: &[&'a ImportColumn]) -> Option<&'a ImportColumn> {
    columns
        .iter()
        .find(|column| match fix.index {
            Some(index) => column.index == index,
            None => column.contact_type == fix.contact_type,
        })
        .copied()
}

/// Значения контактов ячейки [value], разделённые `,` или `;`.
fn split(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split([',', ';'])
        .map(kotlin_trim)
        .filter(|it| !it.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Логическое значение ячейки доп. поля.
fn boolean(raw: &str) -> Option<bool> {
    match raw.to_lowercase().as_str() {
        "true" | "да" | "yes" | "1" | "+" => Some(true),
        "false" | "нет" | "no" | "0" | "-" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::customfields::CustomFieldCommon;
    use athletica_core::values::CustomFieldKey;
    use serde_json::json;

    use super::*;
    use crate::assistant::imports::source::SourceSheet;

    fn source(rows: &[&[Option<&str>]]) -> ImportSource {
        ImportSource {
            sheets: vec![SourceSheet {
                name: "Лист".into(),
                rows: rows
                    .iter()
                    .enumerate()
                    .map(|(index, cells)| SourceRow {
                        n: index as i32 + 1,
                        line: index as i32 + 1,
                        photo: None,
                        cells: cells
                            .iter()
                            .map(|value| SourceCell::of(value.map(str::to_owned)))
                            .collect(),
                    })
                    .collect(),
            }],
        }
    }

    fn args(value: serde_json::Value) -> PrepareImportArgs {
        let mut base = json!({ "sourceId": "s", "headerRow": 1, "columns": [] });
        base.as_object_mut()
            .unwrap()
            .extend(value.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    fn text_field(key: &str, required: bool) -> CustomFieldDefinition {
        CustomFieldDefinition::Text {
            common: CustomFieldCommon {
                field_key: CustomFieldKey::try_from(key.to_owned()).unwrap(),
                label: key.to_owned(),
                is_required: required,
                is_searchable: false,
                is_sortable: false,
            },
            min_length: None,
            max_length: None,
        }
    }

    fn rows(parsed: &ParsedImport) -> Vec<&AssistantImportRow> {
        parsed.candidates.iter().map(|it| &it.view).collect()
    }

    #[test]
    fn row_errors_do_not_block_other_rows() {
        let source = source(&[
            &[Some("ФИО"), Some("Телефон"), Some("Пол"), Some("ДР")],
            &[
                Some("Иванов Иван"),
                Some("8 909 130-22-11"),
                Some("м"),
                Some("04.05.2012"),
            ],
            &[None, Some("89091302212"), Some("м"), None],
            &[Some("Петров Пётр"), Some("плохой"), Some("м"), None],
            &[Some("Сидоров Ян"), None, Some("?"), None],
            &[Some("Орлов Лев"), None, Some("м"), Some("2012-13-40")],
        ]);
        let parsed = parse(
            &source,
            &args(json!({
                "columns": [
                    {"index": 0, "target": "name"},
                    {"index": 1, "target": "contact", "contactType": "PHONE", "contactLabel": " мама "},
                    {"index": 2, "target": "gender"},
                    {"index": 3, "target": "birthday"}
                ],
                "genderValues": {"М": "MALE"}
            })),
            &[],
        )
        .unwrap();
        let rows = rows(&parsed);
        let ok = rows[0].client.as_ref().unwrap();
        assert_eq!(ok.name, "Иванов Иван");
        assert_eq!(ok.gender, Gender::Male);
        assert_eq!(ok.birthday.unwrap().to_string(), "2012-05-04");
        assert_eq!(ok.contacts[0].label.as_deref(), Some("мама"));
        assert!(ok.contacts[0].is_primary);
        assert_eq!(rows[0].sheet.as_deref(), Some("Лист"));
        let errors: Vec<_> = rows[1..]
            .iter()
            .map(|it| (it.error, it.error_field.as_deref()))
            .collect();
        assert_eq!(
            errors,
            [
                (Some(AssistantImportRowError::NameRequired), None),
                (Some(AssistantImportRowError::InvalidContact), Some("PHONE")),
                (
                    Some(AssistantImportRowError::GenderRequired),
                    Some("gender")
                ),
                (Some(AssistantImportRowError::InvalidDate), Some("birthday")),
            ]
        );
        assert_eq!(parsed.names_without_gender, ["Ян"]);
    }

    #[test]
    fn fixes_names_genders_and_contacts() {
        let source = source(&[
            &[
                Some("Фамилия"),
                Some("Имя"),
                Some("Телефон"),
                Some("Телефон 2"),
            ],
            &[
                Some("Иванова"),
                Some("Мария"),
                Some("89091302211"),
                Some("89091302212"),
            ],
        ]);
        let parsed = parse(
            &source,
            &args(json!({
                "columns": [
                    {"index": 0, "target": "last_name"},
                    {"index": 1, "target": "first_name"},
                    {"index": 2, "target": "contact", "contactType": "PHONE"},
                    {"index": 3, "target": "contact", "contactType": "PHONE", "contactLabel": "папа"}
                ],
                "genderByFirstName": {"мария": "FEMALE"},
                "rowFixes": [
                    {"row": 2, "target": "last_name", "value": " Петрова "},
                    {"row": 2, "target": "contact", "contactType": "PHONE", "index": 3, "value": "89091302213"},
                    {"row": 2, "target": "contact", "contactType": "EMAIL", "value": "a@b.ru"}
                ]
            })),
            &[],
        )
        .unwrap();
        let client = rows(&parsed)[0].client.clone().unwrap();
        assert_eq!(client.name, "Петрова Мария");
        assert_eq!(client.gender, Gender::Female);
        let contacts: Vec<_> = client
            .contacts
            .iter()
            .map(|it| (it.value.as_str(), it.label.as_deref()))
            .collect();
        assert_eq!(
            contacts,
            [
                ("89091302211", None),
                ("89091302213", Some("папа")),
                ("a@b.ru", None)
            ]
        );
        assert!(parsed.names_without_gender.is_empty());
    }

    #[test]
    fn uncertain_cells_mark_fields_and_drop_contacts() {
        let mut source = source(&[
            &[Some("ФИО"), Some("Телефон"), Some("Родитель")],
            &[Some("Иванов Иван"), Some("89091302211"), Some("Мама")],
        ]);
        let cells = &mut source.sheets[0].rows[1].cells;
        cells[0].uncertain = true;
        cells[1].uncertain = true;
        cells[2].uncertain = true;
        let parsed = parse(
            &source,
            &args(json!({
                "columns": [
                    {"index": 0, "target": "name"},
                    {"index": 1, "target": "contact", "contactType": "PHONE"},
                    {"index": 2, "target": "custom_field", "fieldKey": "guardian"}
                ],
                "defaultGender": "MALE"
            })),
            &[text_field("guardian", true)],
        )
        .unwrap();
        let row = rows(&parsed)[0];
        assert_eq!(row.status, AssistantImportRowStatus::Ready);
        assert!(row.client.as_ref().unwrap().contacts.is_empty());
        assert_eq!(
            row.warnings,
            [
                AssistantImportWarning::ContactDropped,
                AssistantImportWarning::Uncertain
            ]
        );
        assert_eq!(row.uncertain_fields, ["name", "guardian"]);
        assert_eq!(parsed.uncertain_cells, 3);
    }

    #[test]
    fn required_field_unknown_key_sheet_and_limits() {
        let one = source(&[&[Some("ФИО")], &[Some("Иван")]]);
        let required = parse(
            &one,
            &args(json!({"columns": [{"index": 0, "target": "name"}], "defaultGender": "MALE"})),
            &[text_field("guardian", true)],
        )
        .unwrap();
        assert_eq!(
            rows(&required)[0].error,
            Some(AssistantImportRowError::FieldRequired)
        );
        let code = |args: PrepareImportArgs, source: &ImportSource| {
            parse(source, &args, &[]).unwrap_err().code().to_owned()
        };
        assert_eq!(
            code(
                args(json!({"columns": [{"index": 0, "target": "custom_field", "fieldKey": "x"}]})),
                &one
            ),
            "ASSISTANT_VALIDATION"
        );
        assert_eq!(
            code(
                args(json!({"columns": [{"index": 0, "target": "contact"}]})),
                &one
            ),
            "ASSISTANT_VALIDATION"
        );
        assert_eq!(
            code(args(json!({"sheet": "Другой"})), &one),
            "ASSISTANT_IMPORT_SHEET_UNKNOWN"
        );
        let mut two = one.clone();
        two.sheets.push(SourceSheet {
            name: "Второй".into(),
            rows: Vec::new(),
        });
        assert_eq!(
            code(args(json!({})), &two),
            "ASSISTANT_IMPORT_SHEET_REQUIRED"
        );
        let long: Vec<Vec<Option<&str>>> = (0..=1001).map(|_| vec![Some("Иван")]).collect();
        let long: Vec<&[Option<&str>]> = long.iter().map(Vec::as_slice).collect();
        assert_eq!(
            code(args(json!({"headerRow": 0})), &source(&long)),
            "ASSISTANT_IMPORT_TOO_MANY_ROWS"
        );
    }

    #[test]
    fn repeated_header_and_excluded_rows_are_skipped() {
        let source = source(&[
            &[Some("ФИО"), Some("Телефон")],
            &[Some("Иван Петров"), None],
            &[Some("фио"), Some("телефон.")],
            &[Some("Пётр Иванов"), None],
        ]);
        let parsed = parse(
            &source,
            &args(json!({
                "columns": [{"index": 0, "target": "name"}],
                "excludeRows": [4],
                "defaultGender": "MALE"
            })),
            &[],
        )
        .unwrap();
        assert_eq!(
            rows(&parsed).iter().map(|it| it.row).collect::<Vec<_>>(),
            [2]
        );
    }

    #[test]
    fn classifies_duplicates_in_order() {
        let source = source(&[
            &[Some("ФИО"), Some("Телефон")],
            &[Some("Старый Клиент"), Some("+7 909 130-22-11")],
            &[Some("Новый Ёжик"), Some("89091302212")],
            &[Some("Другой"), Some("8 909 130 22 12")],
            &[Some("новый  ежик"), None],
            &[Some("Однофамилец"), None],
        ]);
        let parsed = parse(
            &source,
            &args(json!({
                "columns": [{"index": 0, "target": "name"}, {"index": 1, "target": "contact", "contactType": "PHONE"}],
                "defaultGender": "MALE"
            })),
            &[],
        )
        .unwrap();
        let known = ClientId::generate();
        let namesake = ClientId::generate();
        let existing = ExistingClients {
            by_phone: HashMap::from([("79091302211".to_owned(), known)]),
            by_name: HashMap::from([("однофамилец".to_owned(), namesake)]),
        };
        let statuses = |decision, included: &[i32]| {
            classify(
                parsed.candidates.clone(),
                &existing,
                decision,
                &included.iter().copied().collect(),
            )
            .into_iter()
            .map(|it| (it.status, it.existing_client_id, it.warnings))
            .collect::<Vec<_>>()
        };
        use AssistantImportRowStatus::*;
        assert_eq!(
            statuses(PossibleDuplicates::Skip, &[]),
            [
                (Exists, Some(known), vec![]),
                (Ready, None, vec![]),
                (DuplicateInFile, None, vec![]),
                (PossibleDuplicate, None, vec![]),
                (PossibleDuplicate, Some(namesake), vec![]),
            ]
        );
        let rows = statuses(PossibleDuplicates::Rows, &[6]);
        assert_eq!(rows[3].0, PossibleDuplicate);
        assert_eq!(
            rows[4],
            (
                Ready,
                Some(namesake),
                vec![AssistantImportWarning::PossibleDuplicate]
            )
        );
        let stored = classify(
            parsed.candidates.clone(),
            &existing,
            PossibleDuplicates::Include,
            &HashSet::new(),
        );
        let again = candidate(&stored[4]);
        assert_eq!(again.view.status, Ready);
        assert!(again.view.warnings.is_empty());
        assert_eq!(again.name_key.as_deref(), Some("однофамилец"));
        assert_eq!(key(" Ёлка \t Зелёная "), "елка зеленая");
    }
}
