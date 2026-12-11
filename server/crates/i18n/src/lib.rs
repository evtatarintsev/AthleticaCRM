//! Тексты ru/en, шаблоны, множественное число и форматирование дат.
//!
//! Отдельный крейт, чтобы частые правки текстов не пересобирали `core` (design.md, D2).
//! Модель `Messages.kt` повторяется кодом, без файлов перевода (design.md, D14):
//!
//! - постоянный текст — константа [`Text`] с переводом на каждый язык;
//! - шаблон с аргументами — функция `fn x(lang: Lang, …) -> String` с исчерпывающим `match lang`,
//!   поэтому новый язык не скомпилируется без всех переводов;
//! - число с существительным — [`PluralText`] по правилам [`plural`];
//! - дата для человека — [`localized_date`].
//!
//! Тексты раздела переносятся вместе с разделом, который их использует.

pub mod attendance;
pub mod auth;
pub mod business_processes;
pub mod clientapp;
pub mod clients;
pub mod finance;
pub mod groups;
pub mod help;
pub mod memberships;
pub mod messaging;
pub mod notifications;
pub mod org;
pub mod payments;
pub mod refdata;
pub mod reports;
pub mod tasks;
pub mod uploads;

pub use athletica_core::lang::Lang;

use jiff::civil::Date;

/// Постоянный текст на всех языках — аналог `LocalizationKey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text {
    /// Русский текст.
    pub ru: &'static str,
    /// Английский текст.
    pub en: &'static str,
}

impl Text {
    /// Текст на языке [lang].
    pub fn get(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Ru => self.ru,
            Lang::En => self.en,
        }
    }
}

/// Формы слова при числе: `one` — 1, 21; `few` — 2–4, 22–24 (только в русском); `many` — остальные.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluralForms {
    /// Форма для «одного» (`занятие`, `session`).
    pub one: &'static str,
    /// Форма для 2–4 (`занятия`); в английском не используется.
    pub few: &'static str,
    /// Форма для остальных чисел (`занятий`, `sessions`).
    pub many: &'static str,
}

/// Форма слова из [forms] для числа [n] на языке [lang] — правила `PluralForms.select` в Kotlin:
/// английский — `one` только для 1; русский — 11–19 → `many`, на 1 → `one`, на 2–4 → `few`, иначе `many`.
pub fn plural(lang: Lang, n: i64, forms: &PluralForms) -> &'static str {
    match lang {
        Lang::En => {
            if n == 1 {
                forms.one
            } else {
                forms.many
            }
        }
        Lang::Ru => {
            let mod10 = n % 10;
            let mod100 = n % 100;
            if (11..=19).contains(&mod100) {
                forms.many
            } else if mod10 == 1 {
                forms.one
            } else if (2..=4).contains(&mod10) {
                forms.few
            } else {
                forms.many
            }
        }
    }
}

/// Слово при числе на всех языках — аналог `PluralKey`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluralText {
    /// Русские формы.
    pub ru: PluralForms,
    /// Английские формы.
    pub en: PluralForms,
}

impl PluralText {
    /// Форма слова для числа [n] на языке [lang].
    pub fn get(&self, lang: Lang, n: i64) -> &'static str {
        match lang {
            Lang::Ru => plural(lang, n, &self.ru),
            Lang::En => plural(lang, n, &self.en),
        }
    }
}

/// Дата в привычном для языка [lang] виде, для текстов, которые читает человек (`Dates.kt`):
/// русский — `12.10.2026`, английский — `Oct 12, 2026`.
pub fn localized_date(date: Date, lang: Lang) -> String {
    match lang {
        Lang::Ru => date.strftime("%d.%m.%Y").to_string(),
        Lang::En => date.strftime("%b %-d, %Y").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const SESSIONS: PluralText = PluralText {
        ru: PluralForms {
            one: "занятие",
            few: "занятия",
            many: "занятий",
        },
        en: PluralForms {
            one: "session",
            few: "sessions",
            many: "sessions",
        },
    };

    #[test]
    fn text_by_language() {
        let text = Text {
            ru: "Клиент не найден",
            en: "Client not found",
        };
        assert_eq!(text.get(Lang::Ru), "Клиент не найден");
        assert_eq!(text.get(Lang::En), "Client not found");
    }

    #[test]
    fn russian_plural_forms() {
        let cases = [
            (0, "занятий"),
            (1, "занятие"),
            (2, "занятия"),
            (4, "занятия"),
            (5, "занятий"),
            (11, "занятий"),
            (12, "занятий"),
            (14, "занятий"),
            (19, "занятий"),
            (21, "занятие"),
            (22, "занятия"),
            (25, "занятий"),
            (101, "занятие"),
            (111, "занятий"),
            (112, "занятий"),
            (1001, "занятие"),
        ];
        cases
            .into_iter()
            .for_each(|(n, form)| assert_eq!(SESSIONS.get(Lang::Ru, n), form, "{n}"));
    }

    #[test]
    fn english_plural_forms() {
        [
            (0, "sessions"),
            (1, "session"),
            (2, "sessions"),
            (11, "sessions"),
            (21, "sessions"),
        ]
        .into_iter()
        .for_each(|(n, form)| assert_eq!(SESSIONS.get(Lang::En, n), form, "{n}"));
    }

    #[test]
    fn dates_like_kotlin() {
        assert_eq!(localized_date(date(2026, 10, 12), Lang::Ru), "12.10.2026");
        assert_eq!(localized_date(date(2026, 10, 12), Lang::En), "Oct 12, 2026");
        assert_eq!(localized_date(date(2026, 3, 1), Lang::Ru), "01.03.2026");
        assert_eq!(localized_date(date(2026, 3, 1), Lang::En), "Mar 1, 2026");
    }
}
