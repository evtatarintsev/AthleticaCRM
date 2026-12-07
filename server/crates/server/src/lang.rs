//! Язык запроса из `Accept-Language` — аналог `langFromRequest` в `routes/EmployeeContexts.kt` (design.md, D14).

use athletica_core::lang::Lang;
use axum::http::HeaderMap;
use axum::http::header::ACCEPT_LANGUAGE;

/// Язык по заголовку `Accept-Language` из [headers]: первый тег списка без веса и региона, без учёта
/// регистра; нет заголовка, он не читается или язык не поддержан — [`Lang::Ru`].
///
/// Как в Kotlin, веса `q` не сравниваются: решает первый тег.
pub fn lang_from_headers(headers: &HeaderMap) -> Lang {
    let header = headers
        .get(ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok());
    lang_from_accept_language(header)
}

/// Язык по значению заголовка `Accept-Language` [header]; правила — [`lang_from_headers`].
pub fn lang_from_accept_language(header: Option<&str>) -> Lang {
    let primary = header.and_then(|value| value.split(',').next()).map(|tag| {
        let tag = tag.trim();
        let tag = tag.split(';').next().unwrap_or(tag);
        tag.split('-').next().unwrap_or(tag).to_lowercase()
    });
    primary
        .and_then(|code| Lang::ALL.into_iter().find(|lang| lang.code() == code))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn supported_languages() {
        assert_eq!(lang_from_accept_language(Some("en")), Lang::En);
        assert_eq!(lang_from_accept_language(Some("ru")), Lang::Ru);
        assert_eq!(
            lang_from_accept_language(Some("en-US,en;q=0.9,ru;q=0.8")),
            Lang::En
        );
        assert_eq!(lang_from_accept_language(Some(" EN-gb ;q=0.7")), Lang::En);
    }

    #[test]
    fn missing_or_unsupported_header_is_russian() {
        assert_eq!(lang_from_accept_language(None), Lang::Ru);
        assert_eq!(lang_from_accept_language(Some("")), Lang::Ru);
        assert_eq!(lang_from_accept_language(Some("de-DE")), Lang::Ru);
        assert_eq!(lang_from_accept_language(Some("*")), Lang::Ru);
    }

    #[test]
    fn first_tag_wins_regardless_of_weight() {
        assert_eq!(
            lang_from_accept_language(Some("de;q=1.0,en;q=0.9")),
            Lang::Ru
        );
        assert_eq!(
            lang_from_accept_language(Some("ru;q=0.1,en;q=0.9")),
            Lang::Ru
        );
    }

    #[test]
    fn reads_header_map() {
        let mut headers = HeaderMap::new();
        assert_eq!(lang_from_headers(&headers), Lang::Ru);
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en"));
        assert_eq!(lang_from_headers(&headers), Lang::En);
    }
}
