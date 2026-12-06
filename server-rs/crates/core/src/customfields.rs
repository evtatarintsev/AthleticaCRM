//! Кастомные поля — аналог `core/customfields` (`CustomFieldValue`, `CustomFieldDefinition`, `displayValue`).

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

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

    #[test]
    fn definition_with_invalid_key_is_rejected() {
        let json = r#"{"fieldType":"text","fieldKey":"BadKey","label":"x","isRequired":false,"isSearchable":false,"isSortable":false}"#;
        assert!(serde_json::from_str::<CustomFieldDefinition>(json).is_err());
    }
}
