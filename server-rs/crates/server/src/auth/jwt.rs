//! Проверка JWT сотрудников и кабинета, выданных Kotlin (`security/JwtConfig.kt`, `ClientAppJwtConfig.kt`):
//! HS256 на общем `JWT_SECRET`, издатель `athletica-crm`, своя аудитория у сотрудников и кабинета (design.md, D11).
//! Источники токена и их порядок — как в `Application.kt` (`httpAuthHeader`) и `clientAppAuthHeader`.

use std::collections::HashSet;

use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, COOKIE};
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::{Map, Value};

/// Издатель токенов.
pub const ISSUER: &str = "athletica-crm";
/// Аудитория токенов сотрудников.
pub const EMPLOYEE_AUDIENCE: &str = "athletica-crm-users";
/// Аудитория токенов кабинета клиента: CRM их не принимает.
pub const CLIENT_AUDIENCE: &str = "athletica-client-app";
/// Cookie с access токеном сотрудника.
pub const EMPLOYEE_COOKIE: &str = "access_token";
/// Cookie с access токеном кабинета.
pub const CLIENT_COOKIE: &str = "client_app_access_token";
/// Claim с типом токена.
pub const CLAIM_TYPE: &str = "type";
/// Claim с сессией входа.
pub const CLAIM_SESSION_ID: &str = "sid";
/// Значение claim типа у access токена.
pub const TYPE_ACCESS: &str = "access";

/// Claims проверенного токена.
pub type Claims = Map<String, Value>;

/// Проверка подписи, издателя, аудитории и сроков токенов.
pub struct JwtVerifier {
    /// Ключ HMAC из `JWT_SECRET`.
    key: DecodingKey,
    /// Правила для токенов сотрудников.
    employee: Validation,
    /// Правила для токенов кабинета.
    client: Validation,
}

impl JwtVerifier {
    /// Проверка токенов, подписанных секретом [secret].
    pub fn new(secret: &str) -> Self {
        Self {
            key: DecodingKey::from_secret(secret.as_bytes()),
            employee: validation(EMPLOYEE_AUDIENCE),
            client: validation(CLIENT_AUDIENCE),
        }
    }

    /// Claims access токена сотрудника [token] — как `validate` провайдера `EmployeeJwt`: подпись, издатель,
    /// аудитория, срок, `type = access` и строковый `sid`; иначе `None` (HTTP 401).
    pub fn employee_claims(&self, token: &str) -> Option<Claims> {
        let claims = decode(token, &self.key, &self.employee)?;
        let access = claims.get(CLAIM_TYPE).and_then(Value::as_str) == Some(TYPE_ACCESS);
        let has_session = claims.get(CLAIM_SESSION_ID).is_some_and(Value::is_string);
        (access && has_session).then_some(claims)
    }

    /// Claims токена кабинета [token] после проверки подписи, издателя, аудитории и срока; тип и сеанс
    /// проверяет вызывающий.
    pub fn client_claims(&self, token: &str) -> Option<Claims> {
        decode(token, &self.key, &self.client)
    }
}

/// Правила проверки, как у верификатора auth0 java-jwt: HS256, издатель, аудитория [audience], `exp` и `nbf`
/// без допуска по времени, если они есть; обязательных claims нет.
fn validation(audience: &str) -> Validation {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[audience]);
    validation.leeway = 0;
    validation.validate_nbf = true;
    validation.required_spec_claims = HashSet::new();
    validation
}

/// Claims токена [token] или `None`, если токен не прошёл проверку [validation].
fn decode(token: &str, key: &DecodingKey, validation: &Validation) -> Option<Claims> {
    jsonwebtoken::decode::<Claims>(token, key, validation)
        .ok()
        .map(|data| data.claims)
}

/// Заголовок `Authorization`, разобранный как в Ktor `parseAuthorizationHeader`.
#[derive(Debug, PartialEq, Eq)]
enum AuthHeader {
    /// Схема `Bearer` (без учёта регистра) с токеном.
    Bearer(String),
    /// Другая схема или не одиночный токен: JWT-провайдер Ktor отвечает 401.
    Other,
}

/// Access токен сотрудника: заголовок `Authorization: Bearer`, а если заголовка нет или он не разбирается —
/// cookie [`EMPLOYEE_COOKIE`]. Заголовок с другой схемой cookie не заменяет — запрос получит 401.
pub fn employee_token(headers: &HeaderMap) -> Option<String> {
    match authorization(headers) {
        Some(AuthHeader::Bearer(token)) => Some(token),
        Some(AuthHeader::Other) => None,
        None => cookie(headers, EMPLOYEE_COOKIE),
    }
}

/// Access токен кабинета: cookie [`CLIENT_COOKIE`] веб-кабинета, а без неё — `Authorization: Bearer`
/// мобильного приложения.
pub fn client_token(headers: &HeaderMap) -> Option<String> {
    cookie(headers, CLIENT_COOKIE).or_else(|| match authorization(headers) {
        Some(AuthHeader::Bearer(token)) => Some(token),
        _ => None,
    })
}

/// Разбор `Authorization`: `None` — заголовка нет или схема не читается (тогда Ktor берёт cookie).
fn authorization(headers: &HeaderMap) -> Option<AuthHeader> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let value = value.trim_start_matches(' ');
    let scheme_end = value
        .find(|c: char| !is_token_char(c))
        .unwrap_or(value.len());
    let (scheme, rest) = value.split_at(scheme_end);
    if scheme.is_empty() {
        return None;
    }
    let token = rest.trim_start_matches(' ');
    let body = token.trim_end_matches('=');
    let token68 = !body.is_empty() && body.chars().all(is_token68_char);
    // shortcut: всё, что не одиночный token68, считается чужой схемой (401); Ktor на части таких заголовков
    // бросает ParseException и берёт cookie — понадобится, только если клиенты начнут слать такие заголовки.
    Some(if token68 && scheme.eq_ignore_ascii_case("bearer") {
        AuthHeader::Bearer(token.to_owned())
    } else {
        AuthHeader::Other
    })
}

/// Символ `token` из RFC 7230 (имя схемы).
fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

/// Символ `token68` из RFC 7235 без завершающих `=`.
fn is_token68_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~+/".contains(c)
}

/// Значение cookie [name] из заголовков `Cookie`; при повторе имени — последнее, как в Ktor.
fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (key.trim() == name).then(|| {
                let value = value.trim();
                value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(value)
                    .to_owned()
            })
        })
        .next_back()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        pairs.iter().for_each(|(name, value)| {
            headers.append(
                axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_str(value).unwrap(),
            );
        });
        headers
    }

    #[test]
    fn employee_token_prefers_header_then_cookie() {
        let both = headers(&[
            ("authorization", "Bearer h.t.x"),
            ("cookie", "access_token=c.t.x"),
        ]);
        assert_eq!(employee_token(&both).as_deref(), Some("h.t.x"));
        let cookie_only = headers(&[("cookie", "a=1; access_token=c.t.x; b=2")]);
        assert_eq!(employee_token(&cookie_only).as_deref(), Some("c.t.x"));
        let lowercase = headers(&[("authorization", "bearer h.t.x")]);
        assert_eq!(employee_token(&lowercase).as_deref(), Some("h.t.x"));
        assert_eq!(employee_token(&HeaderMap::new()), None);
    }

    #[test]
    fn foreign_scheme_does_not_fall_back_to_cookie() {
        let basic = headers(&[
            ("authorization", "Basic dXNlcg=="),
            ("cookie", "access_token=c.t.x"),
        ]);
        assert_eq!(employee_token(&basic), None);
        let bare = headers(&[
            ("authorization", "Bearer"),
            ("cookie", "access_token=c.t.x"),
        ]);
        assert_eq!(employee_token(&bare), None);
    }

    #[test]
    fn unreadable_header_falls_back_to_cookie() {
        let empty = headers(&[("authorization", ""), ("cookie", "access_token=c.t.x")]);
        assert_eq!(employee_token(&empty).as_deref(), Some("c.t.x"));
    }

    #[test]
    fn client_token_prefers_cookie_then_header() {
        let both = headers(&[
            ("authorization", "Bearer h.t.x"),
            ("cookie", "client_app_access_token=c.t.x"),
        ]);
        assert_eq!(client_token(&both).as_deref(), Some("c.t.x"));
        let header_only = headers(&[
            ("authorization", "Bearer h.t.x"),
            ("cookie", "access_token=e.t.x"),
        ]);
        assert_eq!(client_token(&header_only).as_deref(), Some("h.t.x"));
    }

    #[test]
    fn last_repeated_cookie_wins() {
        let repeated = headers(&[
            ("cookie", "access_token=first"),
            ("cookie", "access_token=\"second\""),
        ]);
        assert_eq!(employee_token(&repeated).as_deref(), Some("second"));
    }
}
