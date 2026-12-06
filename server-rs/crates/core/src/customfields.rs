//! Кастомные поля — аналог `core/customfields` (`CustomFieldValue`, `CustomFieldDefinition`, `displayValue`).

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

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
}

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
    fn definition_with_invalid_key_is_rejected() {
        let json = r#"{"fieldType":"text","fieldKey":"BadKey","label":"x","isRequired":false,"isSearchable":false,"isSortable":false}"#;
        assert!(serde_json::from_str::<CustomFieldDefinition>(json).is_err());
    }
}
