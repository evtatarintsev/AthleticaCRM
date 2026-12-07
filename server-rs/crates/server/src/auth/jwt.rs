//! JWT сотрудников и кабинета (`security/JwtConfig.kt`, `ClientAppJwtConfig.kt`): HS256 на общем `JWT_SECRET`,
//! издатель `athletica-crm`, своя аудитория у сотрудников и кабинета (design.md, D11). Проверка принимает токены
//! Kotlin, выпуск токенов сотрудника даёт те же строки, что `JwtConfig` (тот же заголовок, порядок claims и
//! base64url). Источники токена и их порядок — как в `Application.kt` (`httpAuthHeader`) и `clientAppAuthHeader`.

use std::collections::HashSet;

use athletica_core::ids::{
    AuthSessionId, BranchId, ClientAppAccountId, ClientAppSessionId, UserId,
};
use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, COOKIE};
use base64ct::{Base64UrlUnpadded, Encoding};
use domain::auth::AuthUser;
use domain::auth::sessions::IssuedSession;
use domain::clientapp::sessions::IssuedClientAppSession;
use hmac::{Hmac, Mac};
use jiff::Timestamp;
use jsonwebtoken::crypto::{CryptoProvider, JwkUtils};
use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::signature;
use jsonwebtoken::{Algorithm, DecodingKey, Validation};
use serde_json::{Map, Value, json};
use sha2::Sha256;

/// Издатель токенов.
pub const ISSUER: &str = "athletica-crm";
/// Аудитория токенов сотрудников.
pub const EMPLOYEE_AUDIENCE: &str = "athletica-crm-users";
/// Аудитория токенов кабинета клиента: CRM их не принимает.
pub const CLIENT_AUDIENCE: &str = "athletica-client-app";
/// Cookie с access токеном сотрудника.
pub const EMPLOYEE_COOKIE: &str = "access_token";
/// Cookie с refresh токеном сотрудника.
pub const EMPLOYEE_REFRESH_COOKIE: &str = "refresh_token";
/// Cookie с access токеном кабинета.
pub const CLIENT_COOKIE: &str = "client_app_access_token";
/// Cookie с refresh токеном кабинета.
pub const CLIENT_REFRESH_COOKIE: &str = "client_app_refresh_token";
/// Claim с аккаунтом кабинета.
pub const CLAIM_ACCOUNT_ID: &str = "accountId";
/// Claim с типом токена.
pub const CLAIM_TYPE: &str = "type";
/// Claim с сессией входа.
pub const CLAIM_SESSION_ID: &str = "sid";
/// Значение claim типа у access токена.
pub const TYPE_ACCESS: &str = "access";
/// Значение claim типа у refresh токена.
pub const TYPE_REFRESH: &str = "refresh";
/// Заголовок токенов `{"alg":"HS256","typ":"JWT"}` в base64url — как у auth0 java-jwt.
const HEADER: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";

/// Claims проверенного токена.
pub type Claims = Map<String, Value>;

/// Проверка подписи, издателя, аудитории и сроков токенов и выпуск токенов сотрудника — `JwtConfig`.
pub struct Jwt {
    /// Ключ подписи HMAC-SHA256 из `JWT_SECRET`.
    signer: Hmac<Sha256>,
    /// Ключ HMAC из `JWT_SECRET`.
    key: DecodingKey,
    /// Правила для токенов сотрудников.
    employee: Validation,
    /// Правила для токенов кабинета.
    client: Validation,
}

impl Jwt {
    /// Проверка и выпуск токенов с секретом [secret].
    pub fn new(secret: &str) -> Self {
        // повторная установка (второе состояние в тестах) отказывает, но провайдер тот же
        let _ = HS256_ONLY.install_default();
        Self {
            // HMAC принимает ключ любой длины
            signer: Hmac::new_from_slice(secret.as_bytes()).unwrap_or_else(|_| unreachable!()),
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

    /// Claims токена сотрудника [token] любого типа после проверки подписи, издателя, аудитории и срока — как
    /// `jwtConfig.verifier.verify` при обновлении токенов; тип проверяет вызывающий.
    pub fn refresh_claims(&self, token: &str) -> Option<Claims> {
        decode(token, &self.key, &self.employee)
    }

    /// Access токен пользователя [user] в сессии [session_id], действующий до [expires_at] — `makeAccessToken`.
    pub fn access_token(
        &self,
        user: &AuthUser,
        session_id: AuthSessionId,
        expires_at: Timestamp,
    ) -> String {
        self.sign(&json!({
            "iss": ISSUER,
            "aud": EMPLOYEE_AUDIENCE,
            "userId": user.id,
            "orgId": user.org_id,
            "branchId": user.branch_id,
            "employeeId": user.employee_id,
            "username": user.username,
            CLAIM_SESSION_ID: session_id,
            CLAIM_TYPE: TYPE_ACCESS,
            "exp": expires_at.as_second(),
        }))
    }

    /// Refresh токен пользователя [user_id] в филиале [branch_id], принадлежащий сессии [session] и несущий её
    /// действующий `jti`, до [expires_at] — `makeRefreshToken`.
    pub fn refresh_token(
        &self,
        user_id: UserId,
        branch_id: BranchId,
        session: &IssuedSession,
        expires_at: Timestamp,
    ) -> String {
        self.sign(&json!({
            "iss": ISSUER,
            "aud": EMPLOYEE_AUDIENCE,
            "userId": user_id,
            "branchId": branch_id,
            CLAIM_SESSION_ID: session.id,
            "jti": session.refresh_jti,
            CLAIM_TYPE: TYPE_REFRESH,
            "exp": expires_at.as_second(),
        }))
    }

    /// Access токен кабинета аккаунта [account_id] в сеансе [session_id] до [expires_at] —
    /// `ClientAppJwtConfig.accessToken`.
    pub fn client_access_token(
        &self,
        account_id: ClientAppAccountId,
        session_id: ClientAppSessionId,
        expires_at: Timestamp,
    ) -> String {
        self.sign(&json!({
            "iss": ISSUER,
            "aud": CLIENT_AUDIENCE,
            CLAIM_ACCOUNT_ID: account_id,
            CLAIM_SESSION_ID: session_id,
            CLAIM_TYPE: TYPE_ACCESS,
            "exp": expires_at.as_second(),
        }))
    }

    /// Refresh токен кабинета аккаунта [account_id], несущий сеанс [session] и его действующий `jti`, до
    /// [expires_at] — `ClientAppJwtConfig.refreshToken`.
    pub fn client_refresh_token(
        &self,
        account_id: ClientAppAccountId,
        session: &IssuedClientAppSession,
        expires_at: Timestamp,
    ) -> String {
        self.sign(&json!({
            "iss": ISSUER,
            "aud": CLIENT_AUDIENCE,
            CLAIM_ACCOUNT_ID: account_id,
            CLAIM_SESSION_ID: session.id,
            "jti": session.refresh_jti,
            CLAIM_TYPE: TYPE_REFRESH,
            "exp": expires_at.as_second(),
        }))
    }

    /// Подписанный токен с claims [claims] в порядке их записи.
    fn sign(&self, claims: &Value) -> String {
        let payload = format!(
            "{HEADER}.{}",
            Base64UrlUnpadded::encode_string(claims.to_string().as_bytes())
        );
        let mut mac = self.signer.clone();
        mac.update(payload.as_bytes());
        let signature = Base64UrlUnpadded::encode_string(&mac.finalize().into_bytes());
        format!("{payload}.{signature}")
    }
}

/// Криптография `jsonwebtoken` процесса — только проверка HS256 на `hmac`/`sha2`, которые и так собирает sqlx:
/// встроенный провайдер `rust_crypto` тянет RSA, ECDSA и Ed25519 ради ненужных алгоритмов (design.md, D3).
/// Токены сотрудника подписывает [`Jwt::sign`] теми же `hmac`/`sha2`.
static HS256_ONLY: CryptoProvider = CryptoProvider {
    signer_factory: |_, _| Err(ErrorKind::InvalidAlgorithm.into()),
    verifier_factory: |algorithm, key| {
        if *algorithm != Algorithm::HS256 {
            return Err(ErrorKind::InvalidAlgorithm.into());
        }
        let mac = Hmac::<Sha256>::new_from_slice(key.try_get_hmac_secret()?)
            .map_err(|_| ErrorKind::InvalidKeyFormat)?;
        Ok(Box::new(Hs256(mac)))
    },
    jwk_utils: JwkUtils::new_unimplemented(),
};

/// Проверка подписи HMAC-SHA256 с ключом из `JWT_SECRET`.
struct Hs256(Hmac<Sha256>);

impl signature::Verifier<Vec<u8>> for Hs256 {
    fn verify(&self, message: &[u8], signature: &Vec<u8>) -> Result<(), signature::Error> {
        let mut mac = self.0.clone();
        mac.update(message);
        mac.verify_slice(signature)
            .map_err(|_| signature::Error::new())
    }
}

impl jsonwebtoken::crypto::JwtVerifier for Hs256 {
    fn algorithm(&self) -> Algorithm {
        Algorithm::HS256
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
    /// Схема с одиночным токеном (`HttpAuthHeader.Single`).
    Single {
        /// Схема.
        scheme: String,
        /// Токен.
        blob: String,
    },
    /// Схема без токена или с параметрами (`HttpAuthHeader.Parameterized`).
    Parameterized,
}

impl AuthHeader {
    /// Токен схемы `Bearer` (без учёта регистра), как `getBlob` JWT-провайдера Ktor; иначе `None` — 401.
    fn bearer(self) -> Option<String> {
        match self {
            Self::Single { scheme, blob } if scheme.eq_ignore_ascii_case("bearer") => Some(blob),
            _ => None,
        }
    }
}

/// Access токен сотрудника, как `httpAuthHeader` Kotlin: заголовок `Authorization`, а если его нет, схема пуста
/// или разбор бросил исключение — cookie [`EMPLOYEE_COOKIE`]. Разобранный заголовок не схемы `Bearer` cookie
/// не заменяет — запрос получит 401.
pub fn employee_token(headers: &HeaderMap) -> Option<String> {
    match authorization(headers) {
        Some(header) => header.bearer(),
        None => cookie(headers, EMPLOYEE_COOKIE),
    }
}

/// Access токен кабинета: cookie [`CLIENT_COOKIE`] веб-кабинета, а без неё — `Authorization: Bearer`
/// мобильного приложения.
pub fn client_token(headers: &HeaderMap) -> Option<String> {
    cookie(headers, CLIENT_COOKIE).or_else(|| authorization(headers)?.bearer())
}

/// `Authorization` как Ktor `parseAuthorizationHeader` под `runCatching`: `None` — заголовка нет, схема пуста
/// или Ktor бросил бы исключение. Байты заголовка читаются как ISO-8859-1, как их отдаёт Netty.
fn authorization(headers: &HeaderMap) -> Option<AuthHeader> {
    let value: Vec<char> = headers
        .get(AUTHORIZATION)?
        .as_bytes()
        .iter()
        .map(|&byte| char::from(byte))
        .collect();
    parse_authorization(&value)
}

/// Перенос `parseAuthorizationHeader` Ktor 3.5 над символами [s]; исключение Ktor — `None`. Схема проверяется
/// сразу: любой непустой результат Ktor строит с ней, а конструктор бросает на схеме не из token68.
fn parse_authorization(s: &[char]) -> Option<AuthHeader> {
    let start = skip_spaces(s, 0);
    let mut index = start;
    while index < s.len() && is_token_char(s[index]) {
        index += 1;
    }
    let scheme: String = s[start..index].iter().collect();
    index = skip_spaces(s, index);
    if scheme.is_empty() || !is_token68(&scheme) {
        return None;
    }
    if index == s.len() {
        return Some(AuthHeader::Parameterized);
    }
    let token68_end = match_token68(s, index);
    let token68: String = s[index..token68_end].iter().collect();
    let token68 = token68.trim_end_matches(' ');
    if !token68.is_empty() && token68_end == s.len() {
        return is_token68(token68).then(|| AuthHeader::Single {
            scheme,
            blob: token68.to_owned(),
        });
    }
    parameters_to_end(s, index).then_some(AuthHeader::Parameterized)
}

/// Разобраны ли параметры с позиции [start] до конца заголовка, как `matchParameters` Ktor с проверкой имён
/// в конструкторе `Parameterized`; `false` — Ktor бросил бы исключение.
fn parameters_to_end(s: &[char], start: usize) -> bool {
    let mut index = start;
    while index < s.len() {
        let Some(next) = match_parameter(s, index) else {
            return false;
        };
        if next == index {
            return false;
        }
        let delimiter = skip_spaces(s, next);
        if delimiter == s.len() {
            return true;
        }
        if s[delimiter] != ',' {
            return false;
        }
        index = skip_spaces(s, delimiter + 1);
    }
    false
}

/// Конец параметра `имя=значение` с позиции [start], как `matchParameter` Ktor: [start], если это не параметр;
/// `None` — Ktor бросил бы исключение (нет значения, незакрытая кавычка, имя не token68).
fn match_parameter(s: &[char], start: usize) -> Option<usize> {
    let key_start = skip_spaces(s, start);
    let mut index = key_start;
    while index < s.len() && is_token_char(s[index]) {
        index += 1;
    }
    let key: String = s[key_start..index].iter().collect();
    index = skip_spaces(s, index);
    if s.get(index) != Some(&'=') {
        return Some(start);
    }
    index = skip_spaces(s, index + 1);
    if *s.get(index)? == '"' {
        index += 1;
        let mut escaped = false;
        while index < s.len() && (s[index] != '"' || escaped) {
            escaped = !escaped && s[index] == '\\';
            index += 1;
        }
        if index == s.len() {
            return None;
        }
        index += 1;
    } else {
        while index < s.len() && s[index] != ' ' && s[index] != ',' {
            index += 1;
        }
    }
    is_token68(&key).then_some(index)
}

/// Конец token68 с позиции [start] вместе с завершающими `=` и пробелами, как `matchToken68` Ktor.
fn match_token68(s: &[char], start: usize) -> usize {
    let mut index = skip_spaces(s, start);
    while index < s.len() && is_token68_char(s[index]) {
        index += 1;
    }
    while index < s.len() && s[index] == '=' {
        index += 1;
    }
    skip_spaces(s, index)
}

/// Первая позиция не пробела с [start]; Ktor пропускает только U+0020.
fn skip_spaces(s: &[char], start: usize) -> usize {
    start + s[start..].iter().take_while(|&&c| c == ' ').count()
}

/// Подходит ли [value] под `token68Pattern` Ktor: `[a-zA-Z0-9\-._~+/]+=*` целиком.
fn is_token68(value: &str) -> bool {
    let body = value.trim_end_matches('=');
    !body.is_empty() && body.chars().all(is_token68_char)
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
pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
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

    /// Токен сотрудника по заголовку [authorization] при cookie `access_token=cookie`.
    fn with_cookie(authorization: &[u8]) -> Option<String> {
        let mut headers = headers(&[("cookie", "access_token=cookie")]);
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_bytes(authorization).unwrap(),
        );
        employee_token(&headers)
    }

    #[test]
    fn parsed_header_wins_over_cookie_as_in_ktor() {
        let cases: [(&[u8], Option<&str>); 9] = [
            (b"Bearer h.t.x", Some("h.t.x")),
            (b"Bearer a=", Some("a=")),
            (b"  bEaReR   h.t.x==  ", Some("h.t.x==")),
            (b"Bearer", None),
            (b"Basic dXNlcg==", None),
            (b"Bearer a=b", None),
            (b"Bearer a=b, c=\"d e\"", None),
            (b"Bearer a=\"\"", None),
            (b"Bearer a=\"b\\\"c\" , d=e", None),
        ];
        cases.iter().for_each(|(header, expected)| {
            assert_eq!(
                with_cookie(header).as_deref(),
                *expected,
                "{}",
                String::from_utf8_lossy(header)
            );
        });
    }

    #[test]
    fn empty_scheme_or_ktor_exception_falls_back_to_cookie() {
        let cases: [&[u8]; 10] = [
            b"",
            b"Bearer a=b,c=",
            b"   ",
            b"=abc",
            b"Bearer a b",
            b"Bearer =",
            b"Bear!er h.t.x",
            b"Bearer a=\"b",
            b"Bearer a=b c",
            b"Bearer t\xF6k",
        ];
        cases.iter().for_each(|header| {
            assert_eq!(
                with_cookie(header).as_deref(),
                Some("cookie"),
                "{}",
                String::from_utf8_lossy(header)
            );
        });
    }

    #[test]
    fn client_header_is_used_only_when_parsed_as_bearer() {
        let header = |value: &str| headers(&[("authorization", value)]);
        assert_eq!(
            client_token(&header("Bearer h.t.x ")).as_deref(),
            Some("h.t.x")
        );
        assert_eq!(client_token(&header("Bearer a b")), None);
        assert_eq!(client_token(&header("Basic dXNlcg==")), None);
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
