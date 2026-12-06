//! Язык ответа — аналог `core/Lang.kt`.

/// Язык локализуемых текстов; по умолчанию русский.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    /// Английский.
    En,
    /// Русский.
    #[default]
    Ru,
}

impl Lang {
    /// Все поддерживаемые языки.
    pub const ALL: [Self; 2] = [Self::En, Self::Ru];

    /// Код языка (`en`, `ru`), как в теге `Accept-Language`.
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }
}
