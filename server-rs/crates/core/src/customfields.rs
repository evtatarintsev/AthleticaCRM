//! Кастомные поля — аналог `core/customfields` (`CustomFieldValue`, `CustomFieldDefinition`, `displayValue`).

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::errors::AppError;
use crate::values::CustomFieldKey;

/// Типизированное значение кастомного поля; в JSON — объект с дискриминатором `type`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum CustomFieldValue {
    /// Текстовое значение (для text, phone, email, url).
    Text {
        /// Ключ поля.
        field_key: CustomFieldKey,
        /// Значение.
        value: String,
    },
    /// Числовое значение.
    Number {
        /// Ключ поля.
        field_key: CustomFieldKey,
        /// Значение.
        value: f64,
    },
    /// Логическое значение.
    Bool {
        /// Ключ поля.
        field_key: CustomFieldKey,
        /// Значение.
        value: bool,
    },
    /// Дата.
    Date {
        /// Ключ поля.
        field_key: CustomFieldKey,
        /// Значение.
        #[serde(with = "crate::time::date")]
        value: Date,
    },
    /// Значение из списка вариантов.
    Select {
        /// Ключ поля.
        field_key: CustomFieldKey,
        /// Значение.
        value: String,
    },
}

impl CustomFieldValue {
    /// Ключ поля, к которому относится значение.
    pub fn field_key(&self) -> &CustomFieldKey {
        match self {
            Self::Text { field_key, .. }
            | Self::Number { field_key, .. }
            | Self::Bool { field_key, .. }
            | Self::Date { field_key, .. }
            | Self::Select { field_key, .. } => field_key,
        }
    }

    /// Строка для таблицы и экспорта; одинакова в UI и CSV.
    pub fn display_value(&self) -> String {
        match self {
            Self::Text { value, .. } | Self::Select { value, .. } => value.clone(),
            Self::Number { value, .. } => display_number(*value),
            Self::Bool { value, .. } => if *value { "✓" } else { "—" }.to_owned(),
            Self::Date { value, .. } => value.to_string(),
        }
    }
}

/// Число, совпадающее со своим `Long`, — как `Long` (`5`, `-0.0` → `0`); иначе как `Double.toString()` в
/// Kotlin: `2.5`, а вне `[0.001, 10^7)` — `1.23456785E7`, `1.0E-4`. Приведение `as i64` насыщает, как `toLong()`.
fn display_number(value: f64) -> String {
    let long = value as i64;
    if value == long as f64 {
        return long.to_string();
    }
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if (1e-3..1e7).contains(&value.abs()) {
        return value.to_string();
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    if mantissa.contains('.') {
        format!("{mantissa}E{exponent}")
    } else {
        format!("{mantissa}.0E{exponent}")
    }
}

/// Общие поля определения кастомного поля.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomFieldCommon {
    /// Иммутабельный машинный ключ.
    pub field_key: CustomFieldKey,
    /// Отображаемое название поля.
    pub label: String,
    /// Поле обязательно для заполнения.
    #[serde(default)]
    pub is_required: bool,
    /// Поле участвует в поиске.
    #[serde(default)]
    pub is_searchable: bool,
    /// Поле доступно для сортировки.
    #[serde(default)]
    pub is_sortable: bool,
}

/// Определение кастомного поля организации; в JSON — объект с дискриминатором `fieldType`.
/// Настройки типа (варианты, границы) — на варианте, несовместимые поля не собрать.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "fieldType",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum CustomFieldDefinition {
    /// Произвольная строка с необязательными ограничениями длины.
    Text {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
        /// Минимальная длина строки.
        #[serde(default)]
        min_length: Option<i32>,
        /// Максимальная длина строки.
        #[serde(default)]
        max_length: Option<i32>,
    },
    /// Число с необязательными границами.
    Number {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
        /// Минимальное допустимое значение.
        #[serde(default)]
        min_value: Option<i64>,
        /// Максимальное допустимое значение.
        #[serde(default)]
        max_value: Option<i64>,
    },
    /// Календарная дата.
    Date {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
    },
    /// Логический флаг.
    #[serde(rename = "boolean")]
    Bool {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
    },
    /// Номер телефона.
    Phone {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
    },
    /// Адрес электронной почты.
    Email {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
    },
    /// URL-адрес.
    Url {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
    },
    /// Выбор из фиксированного списка вариантов.
    Select {
        /// Общие поля.
        #[serde(flatten)]
        common: CustomFieldCommon,
        /// Допустимые варианты значений.
        #[serde(default)]
        options: Vec<String>,
    },
}

impl CustomFieldDefinition {
    /// Общие поля определения.
    pub fn common(&self) -> &CustomFieldCommon {
        match self {
            Self::Text { common, .. }
            | Self::Number { common, .. }
            | Self::Date { common }
            | Self::Bool { common }
            | Self::Phone { common }
            | Self::Email { common }
            | Self::Url { common }
            | Self::Select { common, .. } => common,
        }
    }

    /// Тип поля — значение enum `custom_field_type` колонки `field_type` и дискриминатор `fieldType`.
    pub fn field_type(&self) -> &'static str {
        match self {
            Self::Text { .. } => "text",
            Self::Number { .. } => "number",
            Self::Date { .. } => "date",
            Self::Bool { .. } => "boolean",
            Self::Phone { .. } => "phone",
            Self::Email { .. } => "email",
            Self::Url { .. } => "url",
            Self::Select { .. } => "select",
        }
    }

    /// JSON определения в записи Kotlin `appJson` (`encodeDefaults = false`): без значений по умолчанию —
    /// `null`, флагов `false` и пустых `options`. Так определение лежит в журнале аудита, а без общих полей —
    /// в колонке `config` ([`Self::config`]).
    pub fn compact_json(&self) -> Map<String, Value> {
        let Ok(Value::Object(mut json)) = serde_json::to_value(self) else {
            unreachable!("определение поля пишется в JSON-объект");
        };
        json.retain(|_, value| {
            !matches!(value, Value::Null | Value::Bool(false)) && *value != json!([])
        });
        json
    }

    /// Настройки типа для колонки `config`: [`Self::compact_json`] без общих полей, у которых свои колонки.
    pub fn config(&self) -> Map<String, Value> {
        let mut json = self.compact_json();
        json.retain(|key, _| !COMMON_KEYS.contains(&key.as_str()));
        json
    }

    /// Определение из строки таблицы: тип [field_type], настройки [config] и общие поля [common] из своих колонок.
    pub fn from_db(
        field_type: &str,
        mut config: Map<String, Value>,
        common: CustomFieldCommon,
    ) -> Result<Self, serde_json::Error> {
        if let Value::Object(common) = serde_json::to_value(common)? {
            config.extend(common);
        }
        config.insert("fieldType".into(), field_type.into());
        serde_json::from_value(Value::Object(config))
    }
}

/// Значения [values] новой записи по определениям [definitions] — `CustomFieldValues.forCreation`: каждое
/// проверяется ([`validate`]), повтор ключа заменяет прежнее значение на его месте, незаполненное обязательное
/// поле — `CUSTOM_FIELD_REQUIRED`.
pub fn values_for_creation(
    definitions: &[CustomFieldDefinition],
    values: Vec<CustomFieldValue>,
) -> Result<Vec<CustomFieldValue>, AppError> {
    let mut created: Vec<CustomFieldValue> = Vec::with_capacity(values.len());
    for value in values {
        validate(definitions, &value)?;
        match created
            .iter_mut()
            .find(|it| it.field_key() == value.field_key())
        {
            Some(existing) => *existing = value,
            None => created.push(value),
        }
    }
    for definition in definitions.iter().filter(|it| it.common().is_required) {
        let key = &definition.common().field_key;
        let filled = is_filled(created.iter().find(|it| it.field_key() == key));
        crate::ensure!(filled, required_field(key));
    }
    Ok(created)
}

/// Полная замена значений [previous] на [values] по определениям [definitions] —
/// `CustomFieldValues.forReplacement`: проверяются только новые и изменённые значения (неизменённые могут
/// относиться к прежним определениям); заполненное раньше обязательное поле нельзя очистить —
/// `CUSTOM_FIELD_REQUIRED`. У повторённого ключа остаётся последнее значение на месте первого.
pub fn values_for_replacement(
    definitions: &[CustomFieldDefinition],
    previous: &[CustomFieldValue],
    values: Vec<CustomFieldValue>,
) -> Result<Vec<CustomFieldValue>, AppError> {
    let stored = |key: &CustomFieldKey| previous.iter().rev().find(|it| it.field_key() == key);
    for value in &values {
        if stored(value.field_key()) != Some(value) {
            validate(definitions, value)?;
        }
    }
    let mut requested: Vec<CustomFieldValue> = Vec::with_capacity(values.len());
    for value in values {
        match requested
            .iter_mut()
            .find(|it| it.field_key() == value.field_key())
        {
            Some(existing) => *existing = value,
            None => requested.push(value),
        }
    }
    for definition in definitions.iter().filter(|it| it.common().is_required) {
        let key = &definition.common().field_key;
        let cleared =
            is_filled(stored(key)) && !is_filled(requested.iter().find(|it| it.field_key() == key));
        crate::ensure!(!cleared, required_field(key));
    }
    Ok(requested)
}

/// Проверяет значение [value] по его определению из [definitions]: поле есть, тип совпадает, вариант из списка,
/// длина текста и диапазон числа в границах.
fn validate(
    definitions: &[CustomFieldDefinition],
    value: &CustomFieldValue,
) -> Result<(), AppError> {
    let key = value.field_key().as_str();
    let definition = crate::ensure_some!(
        definitions
            .iter()
            .find(|it| it.common().field_key == *value.field_key()),
        "UNKNOWN_CUSTOM_FIELD",
        format!("Неизвестное поле: {key}")
    );
    let matches_type = matches!(
        (value, definition),
        (
            CustomFieldValue::Text { .. },
            CustomFieldDefinition::Text { .. }
                | CustomFieldDefinition::Phone { .. }
                | CustomFieldDefinition::Email { .. }
                | CustomFieldDefinition::Url { .. }
        ) | (
            CustomFieldValue::Number { .. },
            CustomFieldDefinition::Number { .. }
        ) | (
            CustomFieldValue::Bool { .. },
            CustomFieldDefinition::Bool { .. }
        ) | (
            CustomFieldValue::Date { .. },
            CustomFieldDefinition::Date { .. }
        ) | (
            CustomFieldValue::Select { .. },
            CustomFieldDefinition::Select { .. }
        )
    );
    crate::ensure!(
        matches_type,
        "CUSTOM_FIELD_TYPE_MISMATCH",
        format!("Неверный тип для поля {key}")
    );
    match (definition, value) {
        (CustomFieldDefinition::Select { options, .. }, CustomFieldValue::Select { value, .. }) => {
            crate::ensure!(
                options.contains(value),
                "CUSTOM_FIELD_INVALID_OPTION",
                format!("Значение «{value}» не входит в варианты поля {key}")
            );
        }
        (
            CustomFieldDefinition::Text {
                min_length,
                max_length,
                ..
            },
            CustomFieldValue::Text { value, .. },
        ) => {
            let length = i64::try_from(value.encode_utf16().count()).unwrap_or(i64::MAX);
            let out = min_length.is_some_and(|min| length < i64::from(min))
                || max_length.is_some_and(|max| length > i64::from(max));
            crate::ensure!(
                !out,
                "CUSTOM_FIELD_OUT_OF_RANGE",
                format!("Недопустимая длина поля {key}")
            );
        }
        (
            CustomFieldDefinition::Number {
                min_value,
                max_value,
                ..
            },
            CustomFieldValue::Number { value, .. },
        ) => {
            let out = !value.is_finite()
                || min_value.is_some_and(|min| *value < min as f64)
                || max_value.is_some_and(|max| *value > max as f64);
            crate::ensure!(
                !out,
                "CUSTOM_FIELD_OUT_OF_RANGE",
                format!("Значение поля {key} вне допустимого диапазона")
            );
        }
        _ => {}
    }
    Ok(())
}

/// Заполнено ли значение: есть, а текст и вариант — не из одних пробелов (`isNotBlank`).
fn is_filled(value: Option<&CustomFieldValue>) -> bool {
    match value {
        None => false,
        Some(CustomFieldValue::Text { value, .. } | CustomFieldValue::Select { value, .. }) => {
            !value.chars().all(crate::values::is_kotlin_whitespace)
        }
        Some(_) => true,
    }
}

/// Ошибка `CUSTOM_FIELD_REQUIRED` для поля [key].
fn required_field(key: &CustomFieldKey) -> AppError {
    AppError::domain(
        "CUSTOM_FIELD_REQUIRED",
        format!("Заполните обязательное поле {}", key.as_str()),
    )
}

/// Общие поля определения в JSON: в БД у них свои колонки, в `config` они не пишутся.
const COMMON_KEYS: [&str; 6] = [
    "fieldType",
    "fieldKey",
    "label",
    "isRequired",
    "isSearchable",
    "isSortable",
];

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn key(value: &str) -> CustomFieldKey {
        CustomFieldKey::try_from(value.to_owned()).unwrap()
    }

    #[test]
    fn value_json_has_type_discriminator() {
        let value = CustomFieldValue::Number {
            field_key: key("weight"),
            value: 72.5,
        };
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(
            json,
            r#"{"type":"number","fieldKey":"weight","value":72.5}"#
        );
        assert_eq!(
            serde_json::from_str::<CustomFieldValue>(&json).unwrap(),
            value
        );
        let date_value: CustomFieldValue =
            serde_json::from_str(r#"{"type":"date","fieldKey":"since","value":"2026-03-01"}"#)
                .unwrap();
        assert_eq!(date_value.display_value(), "2026-03-01");
        assert_eq!(date_value.field_key().as_str(), "since");
    }

    #[test]
    fn display_value_like_kotlin() {
        let number = |value| CustomFieldValue::Number {
            field_key: key("n"),
            value,
        };
        assert_eq!(number(5.0).display_value(), "5");
        assert_eq!(number(2.5).display_value(), "2.5");
        assert_eq!(number(-0.0).display_value(), "0");
        assert_eq!(number(0.001).display_value(), "0.001");
        assert_eq!(number(0.0001).display_value(), "1.0E-4");
        assert_eq!(number(12_345_678.5).display_value(), "1.23456785E7");
        assert_eq!(number(-1.5e-5).display_value(), "-1.5E-5");
        assert_eq!(number(1e20).display_value(), "1.0E20");
        assert_eq!(number(f64::INFINITY).display_value(), "Infinity");
        assert_eq!(
            CustomFieldValue::Bool {
                field_key: key("b"),
                value: true
            }
            .display_value(),
            "✓"
        );
        assert_eq!(
            CustomFieldValue::Bool {
                field_key: key("b"),
                value: false
            }
            .display_value(),
            "—"
        );
        let date = CustomFieldValue::Date {
            field_key: key("d"),
            value: date(2026, 1, 2),
        };
        assert_eq!(date.display_value(), "2026-01-02");
    }

    #[test]
    fn definition_json_matches_kotlin() {
        let json = r#"{"fieldType":"text","fieldKey":"nick","label":"Ник","isRequired":true,"isSearchable":false,"isSortable":false,"minLength":null,"maxLength":20}"#;
        let definition: CustomFieldDefinition = serde_json::from_str(json).unwrap();
        assert_eq!(definition.common().label, "Ник");
        assert_eq!(serde_json::to_string(&definition).unwrap(), json);

        let flag: CustomFieldDefinition =
            serde_json::from_str(r#"{"fieldType":"boolean","fieldKey":"vip","label":"VIP"}"#)
                .unwrap();
        assert!(matches!(flag, CustomFieldDefinition::Bool { ref common } if !common.is_required));
    }

    #[test]
    fn db_columns_like_kotlin_app_json() {
        let select: CustomFieldDefinition = serde_json::from_str(
            r#"{"fieldType":"select","fieldKey":"size","label":"Размер","isRequired":true,"options":["S","M"]}"#,
        )
        .unwrap();
        assert_eq!(select.field_type(), "select");
        assert_eq!(
            Value::Object(select.config()),
            json!({"options": ["S", "M"]})
        );
        assert_eq!(
            Value::Object(select.compact_json()),
            json!({"fieldType": "select", "fieldKey": "size", "label": "Размер", "isRequired": true, "options": ["S", "M"]})
        );
        let text: CustomFieldDefinition = serde_json::from_str(
            r#"{"fieldType":"text","fieldKey":"nick","label":"Ник","maxLength":20}"#,
        )
        .unwrap();
        assert_eq!(Value::Object(text.config()), json!({"maxLength": 20}));
        let empty: CustomFieldDefinition =
            serde_json::from_str(r#"{"fieldType":"select","fieldKey":"e","label":"E"}"#).unwrap();
        assert_eq!(Value::Object(empty.config()), json!({}));

        let restored =
            CustomFieldDefinition::from_db("select", select.config(), select.common().clone())
                .unwrap();
        assert_eq!(restored, select);
    }

    fn definitions() -> Vec<CustomFieldDefinition> {
        serde_json::from_value(json!([
            {"fieldType": "text", "fieldKey": "nick", "label": "Ник", "isRequired": true, "maxLength": 3},
            {"fieldType": "number", "fieldKey": "weight", "label": "Вес", "minValue": 10, "maxValue": 100},
            {"fieldType": "select", "fieldKey": "size", "label": "Размер", "options": ["S", "M"]},
            {"fieldType": "phone", "fieldKey": "phone", "label": "Телефон"}
        ]))
        .unwrap()
    }

    fn text(key_value: &str, value: &str) -> CustomFieldValue {
        CustomFieldValue::Text {
            field_key: key(key_value),
            value: value.into(),
        }
    }

    fn code(result: Result<Vec<CustomFieldValue>, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[test]
    fn creation_validates_values_and_required_fields_like_kotlin() {
        let defs = definitions();
        let created = values_for_creation(
            &defs,
            vec![text("nick", "ab"), text("phone", "1"), text("nick", "abc")],
        )
        .unwrap();
        assert_eq!(created, vec![text("nick", "abc"), text("phone", "1")]);
        assert_eq!(
            code(values_for_creation(&defs, vec![text("phone", "1")])),
            "CUSTOM_FIELD_REQUIRED"
        );
        assert_eq!(
            code(values_for_creation(&defs, vec![text("nick", "  ")])),
            "CUSTOM_FIELD_REQUIRED"
        );
        assert_eq!(
            code(values_for_creation(&defs, vec![text("nick", "abcd")])),
            "CUSTOM_FIELD_OUT_OF_RANGE"
        );
        assert_eq!(
            code(values_for_creation(&defs, vec![text("other", "a")])),
            "UNKNOWN_CUSTOM_FIELD"
        );
        assert_eq!(
            code(values_for_creation(&defs, vec![text("weight", "a")])),
            "CUSTOM_FIELD_TYPE_MISMATCH"
        );
        let number = |value| CustomFieldValue::Number {
            field_key: key("weight"),
            value,
        };
        assert_eq!(
            code(values_for_creation(
                &defs,
                vec![text("nick", "a"), number(100.5)]
            )),
            "CUSTOM_FIELD_OUT_OF_RANGE"
        );
        assert!(values_for_creation(&defs, vec![text("nick", "a"), number(100.0)]).is_ok());
        let size = CustomFieldValue::Select {
            field_key: key("size"),
            value: "XL".into(),
        };
        let error = values_for_creation(&defs, vec![text("nick", "a"), size]).unwrap_err();
        assert_eq!(error.code(), "CUSTOM_FIELD_INVALID_OPTION");
        assert_eq!(
            error.to_string(),
            "CUSTOM_FIELD_INVALID_OPTION: Значение «XL» не входит в варианты поля size"
        );
    }

    #[test]
    fn replacement_keeps_unchanged_values_of_old_definitions() {
        let defs = definitions();
        let legacy = text("legacy", "old");
        let previous = vec![text("nick", "abc"), legacy.clone()];
        let replaced =
            values_for_replacement(&defs, &previous, vec![legacy.clone(), text("nick", "x")])
                .unwrap();
        assert_eq!(replaced, vec![legacy.clone(), text("nick", "x")]);
        assert_eq!(
            code(values_for_replacement(
                &defs,
                &previous,
                vec![legacy.clone()]
            )),
            "CUSTOM_FIELD_REQUIRED"
        );
        assert_eq!(
            code(values_for_replacement(
                &defs,
                &[],
                vec![text("legacy", "new")]
            )),
            "UNKNOWN_CUSTOM_FIELD"
        );
        assert!(values_for_replacement(&defs, &[], vec![]).is_ok());
    }

    #[test]
    fn definition_with_invalid_key_is_rejected() {
        let json = r#"{"fieldType":"text","fieldKey":"BadKey","label":"x","isRequired":false,"isSearchable":false,"isSortable":false}"#;
        assert!(serde_json::from_str::<CustomFieldDefinition>(json).is_err());
    }
}
