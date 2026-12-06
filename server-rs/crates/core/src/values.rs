//! Типы-инварианты (умные конструкторы) — аналог `NonBlankName`, `PositiveInt`, `TimeZoneId`,
//! `CustomFieldKey`, `ClientNoteText`, `WidgetHorizon` (design.md, D8).
//!
//! Значение создаётся только через `TryFrom`, который бросает [`AppError::Domain`] с кодом Kotlin-версии;
//! serde читает тип через тот же `TryFrom`, поэтому негодное значение в теле запроса — ошибка разбора (400).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::errors::AppError;

/// Общие для типов-инвариантов преобразования: обратно в исходный тип, `Display` и доступ к значению.
macro_rules! value_conversions {
    ($name:ident, $raw:ty) => {
        impl From<$name> for $raw {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

/// Пробельный ли символ [c] для Kotlin `String.trim()`: `Character.isWhitespace || Character.isSpaceChar`.
///
/// Отличие от [`char::is_whitespace`] (Unicode White_Space): Kotlin не считает пробелом U+0085, но считает
/// разделители U+001C–U+001F.
pub fn is_kotlin_whitespace(c: char) -> bool {
    matches!(c, '\u{1C}'..='\u{1F}') || (c.is_whitespace() && c != '\u{85}')
}

/// Строка [value] без пробельных символов по краям — как Kotlin `String.trim()`.
pub fn kotlin_trim(value: &str) -> &str {
    value.trim_matches(is_kotlin_whitespace)
}

/// Непустое имя или заголовок; пробелы по краям обрезаются. Пустое — `NAME_REQUIRED`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NonBlankName(String);

impl NonBlankName {
    /// Значение имени.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NonBlankName {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let normalized = kotlin_trim(&value);
        crate::ensure!(
            !normalized.is_empty(),
            "NAME_REQUIRED",
            "Имя или заголовок не может быть пустым"
        );
        Ok(Self(normalized.to_owned()))
    }
}

value_conversions!(NonBlankName, String);

/// Положительное целое (больше нуля). Иначе — `POSITIVE_VALUE_REQUIRED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub struct PositiveInt(i32);

impl PositiveInt {
    /// Значение числа.
    pub fn get(self) -> i32 {
        self.0
    }
}

impl TryFrom<i32> for PositiveInt {
    type Error = AppError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        crate::ensure!(
            value > 0,
            "POSITIVE_VALUE_REQUIRED",
            "Значение должно быть положительным"
        );
        Ok(Self(value))
    }
}

value_conversions!(PositiveInt, i32);

/// Идентификатор часового пояса IANA (`Europe/Moscow`); неизвестный — `INVALID_TIMEZONE`.
///
/// Смещения вида `+03:00` не принимаются: PostgreSQL читает POSIX-смещения с обратным знаком, а пояс
/// организации подставляется в `AT TIME ZONE`. Сравнение с базой поясов точное, с учётом регистра.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeZoneId(String);

impl TimeZoneId {
    /// Идентификатор пояса.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TimeZoneId {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let known = jiff::tz::db()
            .available()
            .any(|name| name.as_str() == value);
        crate::ensure!(known, "INVALID_TIMEZONE", "Неизвестный часовой пояс");
        Ok(Self(value))
    }
}

value_conversions!(TimeZoneId, String);

/// Машинный ключ кастомного поля: только `[a-z_]+`. Иначе — `INVALID_FIELD_KEY`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CustomFieldKey(String);

impl CustomFieldKey {
    /// Значение ключа.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CustomFieldKey {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = !value.is_empty() && value.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        crate::ensure!(
            valid,
            "INVALID_FIELD_KEY",
            "Ключ поля должен содержать только строчные латинские буквы и символ подчёркивания"
        );
        Ok(Self(value))
    }
}

value_conversions!(CustomFieldKey, String);

/// Текст заметки о клиенте: непустой после обрезки пробелов, не длиннее [`ClientNoteText::MAX_LENGTH`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ClientNoteText(String);

impl ClientNoteText {
    /// Наибольшая длина текста в UTF-16 единицах, как `String.length` в Kotlin.
    pub const MAX_LENGTH: usize = 2000;

    /// Текст заметки.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ClientNoteText {
    type Error = AppError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let trimmed = kotlin_trim(&value);
        crate::ensure!(
            !trimmed.is_empty(),
            "EMPTY_CLIENT_NOTE_TEXT",
            "Текст заметки не может быть пустым"
        );
        crate::ensure!(
            trimmed.encode_utf16().count() <= Self::MAX_LENGTH,
            "CLIENT_NOTE_TEXT_TOO_LONG",
            format!(
                "Текст заметки не может быть длиннее {} символов",
                Self::MAX_LENGTH
            )
        );
        Ok(Self(trimmed.to_owned()))
    }
}

value_conversions!(ClientNoteText, String);

/// Горизонт показа виджета расписания в днях, от [`WidgetHorizon::MIN_DAYS`] до [`WidgetHorizon::MAX_DAYS`].
/// Вне диапазона — `INVALID_WIDGET_HORIZON`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub struct WidgetHorizon(i32);

impl WidgetHorizon {
    /// Наименьший допустимый горизонт в днях.
    pub const MIN_DAYS: i32 = 7;
    /// Наибольший допустимый горизонт в днях.
    pub const MAX_DAYS: i32 = 90;
    /// Горизонт нового виджета — месяц.
    pub const DEFAULT: Self = Self(30);

    /// Горизонт в днях.
    pub fn days(self) -> i32 {
        self.0
    }
}

impl TryFrom<i32> for WidgetHorizon {
    type Error = AppError;

    fn try_from(days: i32) -> Result<Self, Self::Error> {
        crate::ensure!(
            (Self::MIN_DAYS..=Self::MAX_DAYS).contains(&days),
            "INVALID_WIDGET_HORIZON",
            format!(
                "Горизонт виджета должен быть от {} до {} дней",
                Self::MIN_DAYS,
                Self::MAX_DAYS
            )
        );
        Ok(Self(days))
    }
}

value_conversions!(WidgetHorizon, i32);

#[cfg(test)]
mod tests {
    use super::*;

    fn code<T: fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[test]
    fn trim_matches_kotlin_whitespace() {
        assert_eq!(
            kotlin_trim("\u{1C}\u{1F} Ада\t\u{A0}\u{2028}\u{3000}"),
            "Ада"
        );
        assert_eq!(kotlin_trim("\u{85}Ада\u{85}"), "\u{85}Ада\u{85}");
        assert_eq!(
            NonBlankName::try_from("\u{1D}Ада\u{1E}".to_owned())
                .unwrap()
                .as_str(),
            "Ада"
        );
        assert_eq!(
            NonBlankName::try_from("\u{85}".to_owned())
                .unwrap()
                .as_str(),
            "\u{85}"
        );
        assert_eq!(
            code(ClientNoteText::try_from("\u{1C}\u{1F}".to_owned())),
            "EMPTY_CLIENT_NOTE_TEXT"
        );
        assert_eq!(
            ClientNoteText::try_from("\u{85}заметка".to_owned())
                .unwrap()
                .as_str(),
            "\u{85}заметка"
        );
    }

    #[test]
    fn non_blank_name_trims_and_rejects_blank() {
        assert_eq!(
            NonBlankName::try_from("  Ада ".to_owned())
                .unwrap()
                .as_str(),
            "Ада"
        );
        assert_eq!(
            code(NonBlankName::try_from(" \t ".to_owned())),
            "NAME_REQUIRED"
        );
        assert!(serde_json::from_str::<NonBlankName>(r#""  ""#).is_err());
    }

    #[test]
    fn positive_int_rejects_zero_and_negative() {
        assert_eq!(PositiveInt::try_from(1).unwrap().get(), 1);
        assert_eq!(code(PositiveInt::try_from(0)), "POSITIVE_VALUE_REQUIRED");
        assert_eq!(code(PositiveInt::try_from(-1)), "POSITIVE_VALUE_REQUIRED");
        assert!(serde_json::from_str::<PositiveInt>("0").is_err());
        assert_eq!(
            serde_json::to_string(&PositiveInt::try_from(5).unwrap()).unwrap(),
            "5"
        );
    }

    #[test]
    fn time_zone_accepts_iana_only() {
        assert_eq!(
            TimeZoneId::try_from("Europe/Moscow".to_owned())
                .unwrap()
                .as_str(),
            "Europe/Moscow"
        );
        assert_eq!(
            code(TimeZoneId::try_from("+03:00".to_owned())),
            "INVALID_TIMEZONE"
        );
        assert_eq!(
            code(TimeZoneId::try_from("Mars/Olympus".to_owned())),
            "INVALID_TIMEZONE"
        );
        assert_eq!(
            code(TimeZoneId::try_from("europe/moscow".to_owned())),
            "INVALID_TIMEZONE"
        );
    }

    #[test]
    fn custom_field_key_like_kotlin() {
        ["first_name", "a", "___"].into_iter().for_each(|key| {
            assert_eq!(
                CustomFieldKey::try_from(key.to_owned()).unwrap().as_str(),
                key
            );
        });
        ["FirstName", "field1", "with-dash", "", "first name"]
            .into_iter()
            .for_each(|key| {
                assert_eq!(
                    code(CustomFieldKey::try_from(key.to_owned())),
                    "INVALID_FIELD_KEY",
                    "{key}"
                );
            });
        let key = CustomFieldKey::try_from("custom_key".to_owned()).unwrap();
        assert_eq!(key.to_string(), "custom_key");
    }

    #[test]
    fn custom_field_key_json() {
        let key = CustomFieldKey::try_from("first_name".to_owned()).unwrap();
        assert_eq!(serde_json::to_string(&key).unwrap(), r#""first_name""#);
        assert_eq!(
            serde_json::from_str::<CustomFieldKey>(r#""first_name""#).unwrap(),
            key
        );
        assert!(serde_json::from_str::<CustomFieldKey>(r#""BadKey""#).is_err());
        assert!(serde_json::from_str::<CustomFieldKey>(r#""field1""#).is_err());
    }

    #[test]
    fn client_note_text_trims_and_limits_length() {
        assert_eq!(
            ClientNoteText::try_from(" заметка ".to_owned())
                .unwrap()
                .as_str(),
            "заметка"
        );
        assert_eq!(
            code(ClientNoteText::try_from("   ".to_owned())),
            "EMPTY_CLIENT_NOTE_TEXT"
        );
        assert!(ClientNoteText::try_from("я".repeat(2000)).is_ok());
        assert_eq!(
            code(ClientNoteText::try_from("я".repeat(2001))),
            "CLIENT_NOTE_TEXT_TOO_LONG"
        );
        assert_eq!(
            code(ClientNoteText::try_from("😀".repeat(1001))),
            "CLIENT_NOTE_TEXT_TOO_LONG"
        );
    }

    #[test]
    fn widget_horizon_from_7_to_90() {
        [6, 91].into_iter().for_each(|days| {
            assert_eq!(
                code(WidgetHorizon::try_from(days)),
                "INVALID_WIDGET_HORIZON"
            );
            assert!(serde_json::from_str::<WidgetHorizon>(&days.to_string()).is_err());
        });
        [7, 90].into_iter().for_each(|days| {
            assert_eq!(
                serde_json::from_str::<WidgetHorizon>(&days.to_string())
                    .unwrap()
                    .days(),
                days
            );
        });
        assert_eq!(WidgetHorizon::DEFAULT.days(), 30);
    }
}
