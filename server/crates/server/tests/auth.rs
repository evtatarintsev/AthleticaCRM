//! Аутентификация на токенах и хеше, выданных Kotlin-кодом (`fixtures/kotlin_auth.json`, эталон
//! заморожен): токен принимается в заголовке и в cookie, отозванная сессия и
//! заблокированный сотрудник получают 401 (design.md, D11; задача 3.7).
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use std::sync::{Arc, Mutex};

use athletica_core::auth::{AuthResolver, BranchAccess, ClientAccountCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    AuthSessionId, BranchId, ClientAppAccountId, ClientAppSessionId, ClientId, EmployeeId, OrgId,
    UserId,
};
use athletica_core::lang::Lang;
use athletica_core::money::{Currency, Money};
use athletica_core::permissions::UserPermission;
use athletica_core::testing::TestDb;
use athletica_core::testing::clientapp::{ClientAppFixture, MOM, MOM_DIGITS};
use athletica_core::values::is_kotlin_whitespace;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::request::Parts;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use base64ct::{Base64UrlUnpadded, Encoding};
use domain::auth::AuthUser;
use domain::auth::sessions::IssuedSession;
use domain::client_contacts::PhoneDigits;
use domain::clientapp::codes::{
    CallCheck, CallCheckStart, CallCheckStatus, CodeDeliveryError, ProviderFuture,
    VerificationCode, VerificationCodeSender,
};
use domain::clientapp::sessions::IssuedClientAppSession;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use server::auth::client_profile;
use server::auth::jwt::Jwt;
use server::auth::password::password_matches;
use server::config::Config;
use server::state::AppState;
use tower::ServiceExt;
use uuid::Uuid;

/// Токены, хеш и идентификаторы, выданные Kotlin.
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/kotlin_auth.json")).unwrap()
}

fn text(fixture: &Value, key: &str) -> String {
    fixture[key].as_str().unwrap().to_owned()
}

fn uuid(fixture: &Value, key: &str) -> Uuid {
    text(fixture, key).parse().unwrap()
}

/// База с организацией, пользователем, сотрудником и сессией из фикстуры; у сотрудника роль с
/// `CAN_VIEW_FINANCE` и `CAN_MANAGE_TASKS`, отзыв `CAN_MANAGE_TASKS`, выдача `CAN_USE_ASSISTANT`, один филиал.
async fn database(fixture: &Value) -> TestDb {
    let db = TestDb::new().await.unwrap();
    let (org, user, employee) = (
        uuid(fixture, "orgId"),
        uuid(fixture, "userId"),
        uuid(fixture, "employeeId"),
    );
    let branch = uuid(fixture, "branchId");
    let statements = [
        "INSERT INTO organizations (id, name, currency) VALUES ($1, 'Школа', 'RUB')",
        "INSERT INTO users (id, login, password_hash) VALUES ($2, 'owner@example.com', $6)",
        "INSERT INTO employees (id, user_id, org_id, name, is_owner, all_branches_access)
         VALUES ($3, $2, $1, 'Ада', true, false)",
        "INSERT INTO branches (id, org_id, name) VALUES ($5, $1, 'Центр')",
        "INSERT INTO employee_branches (employee_id, branch_id) VALUES ($3, $5)",
        "INSERT INTO roles (id, org_id, name) VALUES ('00000000-0000-7000-8000-000000000001', $1, 'Тренер')",
        "INSERT INTO role_permissions (role_id, permission_key)
         VALUES ('00000000-0000-7000-8000-000000000001', 'CAN_VIEW_FINANCE'),
                ('00000000-0000-7000-8000-000000000001', 'CAN_MANAGE_TASKS')",
        "INSERT INTO employee_roles (employee_id, role_id) VALUES ($3, '00000000-0000-7000-8000-000000000001')",
        "INSERT INTO employee_permission_overrides (employee_id, permission_key, is_granted)
         VALUES ($3, 'CAN_MANAGE_TASKS', false), ($3, 'CAN_USE_ASSISTANT', true)",
        "INSERT INTO auth_sessions (id, user_id, org_id, created_at, last_seen_at, refresh_jti, rotated_at)
         VALUES ($4, $2, $1, now(), now(), gen_random_uuid(), now())",
    ];
    for sql in statements {
        sqlx::query(sql)
            .bind(org)
            .bind(user)
            .bind(employee)
            .bind(uuid(fixture, "sessionId"))
            .bind(branch)
            .bind(text(fixture, "passwordHash"))
            .execute(&db.pool)
            .await
            .unwrap();
    }
    db
}

/// Состояние сервера с секретом фикстуры и тестовыми часами над базой [db].
fn state(fixture: &Value, db: &TestDb) -> Arc<AppState> {
    let secret = text(fixture, "jwtSecret");
    let config = Config::from_lookup(|name| match name {
        "JWT_SECRET" => Some(secret.clone()),
        "E2E_TEST_HOOKS_TOKEN" => Some("hooks".into()),
        _ => None,
    })
    .unwrap();
    Arc::new(AppState::new(&config, db.pool.clone()).unwrap())
}

/// Приложение с маршрутами, которые отдают собранный контекст сотрудника и аккаунта кабинета.
fn app(state: Arc<AppState>) -> Router {
    async fn employee(
        State(state): State<Arc<AppState>>,
        parts: Parts,
    ) -> Result<String, AppError> {
        let ctx = state.employee(&parts).await?;
        let mut permissions: Vec<_> = [
            UserPermission::CanViewFinance,
            UserPermission::CanManageTasks,
            UserPermission::CanUseAssistant,
            UserPermission::CanViewReports,
        ]
        .into_iter()
        .filter(|p| ctx.employee.permissions.has_permission(*p))
        .map(|p| serde_json::to_value(p).unwrap())
        .collect();
        permissions.sort_by_key(Value::to_string);
        let branches = match &ctx.employee.available_branches {
            BranchAccess::All => json!("ALL"),
            BranchAccess::Selected(ids) => json!(ids),
        };
        Ok(json!({
            "lang": ctx.lang.code(),
            "orgId": ctx.org_id,
            "userId": ctx.user_id,
            "branchId": ctx.branch_id,
            "employeeId": ctx.employee.id,
            "sessionId": ctx.session_id,
            "username": ctx.username,
            "name": ctx.employee.name,
            "isOwner": ctx.employee.is_owner,
            "isActive": ctx.employee.is_active,
            "currency": ctx.currency.code(),
            "clientIp": ctx.client_ip,
            "permissions": permissions,
            "branches": branches,
        })
        .to_string())
    }
    async fn client(State(state): State<Arc<AppState>>, parts: Parts) -> Result<String, AppError> {
        let ctx = state.client_account(&parts).await?;
        Ok(json!({ "accountId": ctx.account_id, "sessionId": ctx.session_id, "lang": ctx.lang.code() })
            .to_string())
    }
    server::http::with_error_handling(
        Router::new()
            .route("/employee", get(employee))
            .route("/client", get(client))
            .with_state(state),
    )
}

/// Статус и тело ответа [app] на `GET` [path] с заголовками [headers].
async fn call(app: &Router, path: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
    let request = headers
        .iter()
        .fold(Request::get(path), |request, (name, value)| {
            request.header(*name, *value)
        })
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

const UNAUTHORIZED: (StatusCode, &str) = (StatusCode::UNAUTHORIZED, "Token expired or invalid");

fn unauthorized((status, body): (StatusCode, String)) {
    assert_eq!((status, body.as_str()), UNAUTHORIZED);
}

#[test]
fn kotlin_password_hash_verifies() {
    let fixture = fixture();
    let hash = text(&fixture, "passwordHash");
    assert!(password_matches(&text(&fixture, "password"), &hash));
    assert!(!password_matches("Пароль-124 secret", &hash));
}

#[test]
fn trim_matches_kotlin_whitespace_set() {
    let kotlin: Vec<u32> = serde_json::from_value(fixture()["kotlinWhitespace"].clone()).unwrap();
    let rust: Vec<u32> = (0..=0xFFFF_u32)
        .filter_map(char::from_u32)
        .filter(|c| is_kotlin_whitespace(*c))
        .map(u32::from)
        .collect();
    assert_eq!(rust, kotlin);
}

#[tokio::test]
async fn kotlin_employee_token_is_accepted_in_header_and_cookie() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let state = state(&fixture, &db);
    let business_now: Timestamp = "2099-03-01T10:00:00Z".parse().unwrap();
    state
        .test_clock
        .as_ref()
        .unwrap()
        .set(business_now)
        .unwrap();
    let app = app(state);
    let token = text(&fixture, "employeeToken");
    let expected = json!({
        "lang": "en",
        "orgId": text(&fixture, "orgId"),
        "userId": text(&fixture, "userId"),
        "branchId": text(&fixture, "branchId"),
        "employeeId": text(&fixture, "employeeId"),
        "sessionId": text(&fixture, "sessionId"),
        "username": "owner@example.com",
        "name": "Ада",
        "isOwner": true,
        "isActive": true,
        "currency": "RUB",
        "clientIp": "10.0.0.7",
        "permissions": ["CAN_USE_ASSISTANT", "CAN_VIEW_FINANCE"],
        "branches": [text(&fixture, "branchId")],
    });

    let header = format!("Bearer {token}");
    let cookie = format!("theme=dark; access_token={token}");
    for auth in [
        ("authorization", header.as_str()),
        ("cookie", cookie.as_str()),
    ] {
        let (status, body) = call(
            &app,
            "/employee",
            &[
                auth,
                ("accept-language", "en-US"),
                ("x-forwarded-for", "1.2.3.4, 10.0.0.7"),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
    }

    let last_seen: jiff_sqlx::Timestamp =
        sqlx::query_scalar("SELECT last_seen_at FROM employees WHERE id = $1")
            .bind(uuid(&fixture, "employeeId"))
            .fetch_one(&db.pool)
            .await
            .unwrap();
    let last_seen = last_seen.to_jiff();
    assert!(
        last_seen >= business_now && last_seen < business_now + SignedDuration::from_secs(5),
        "активность отмечена бизнес-временем: {last_seen}"
    );
}

#[tokio::test]
async fn token_of_unknown_employee_or_organization_gets_401() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    let app = app(state(&fixture, &db));
    let header = format!("Bearer {}", text(&fixture, "employeeToken"));
    unauthorized(call(&app, "/employee", &[("authorization", &header)]).await);
}

#[tokio::test]
async fn employee_without_login_is_not_active() {
    let fixture = fixture();
    let db = database(&fixture).await;
    sqlx::query("UPDATE employees SET user_id = NULL WHERE id = $1")
        .bind(uuid(&fixture, "employeeId"))
        .execute(&db.pool)
        .await
        .unwrap();
    let app = app(state(&fixture, &db));
    let header = format!("Bearer {}", text(&fixture, "employeeToken"));
    let (status, body) = call(&app, "/employee", &[("authorization", &header)]).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["isActive"],
        false
    );
}

#[tokio::test]
async fn revoked_session_and_blocked_employee_get_401() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let app = app(state(&fixture, &db));
    let header = format!("Bearer {}", text(&fixture, "employeeToken"));
    let cookie = format!("access_token={}", text(&fixture, "employeeToken"));

    sqlx::query("UPDATE employees SET blocked_at = now() WHERE id = $1")
        .bind(uuid(&fixture, "employeeId"))
        .execute(&db.pool)
        .await
        .unwrap();
    unauthorized(call(&app, "/employee", &[("authorization", &header)]).await);

    sqlx::query("UPDATE employees SET blocked_at = NULL WHERE id = $1")
        .bind(uuid(&fixture, "employeeId"))
        .execute(&db.pool)
        .await
        .unwrap();
    assert_eq!(
        call(&app, "/employee", &[("authorization", &header)])
            .await
            .0,
        StatusCode::OK
    );

    sqlx::query("DELETE FROM auth_sessions WHERE id = $1")
        .bind(uuid(&fixture, "sessionId"))
        .execute(&db.pool)
        .await
        .unwrap();
    unauthorized(call(&app, "/employee", &[("authorization", &header)]).await);
    unauthorized(call(&app, "/employee", &[("cookie", &cookie)]).await);
}

#[tokio::test]
async fn invalid_employee_tokens_get_401() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let app = app(state(&fixture, &db));
    unauthorized(call(&app, "/employee", &[]).await);
    for key in [
        "expiredEmployeeToken",
        "employeeRefreshToken",
        "foreignEmployeeToken",
        "clientToken",
    ] {
        let header = format!("Bearer {}", text(&fixture, key));
        unauthorized(call(&app, "/employee", &[("authorization", &header)]).await);
    }
    let cookie = format!("access_token={}", text(&fixture, "employeeToken"));
    unauthorized(
        call(
            &app,
            "/employee",
            &[("authorization", "Basic dXNlcg=="), ("cookie", &cookie)],
        )
        .await,
    );
    let (status, body) = call(
        &app,
        "/employee",
        &[("authorization", "Bearer a b"), ("cookie", &cookie)],
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "заголовок, на котором Ktor бросает исключение, уступает cookie: {body}"
    );
}

/// База с аккаунтом и сеансом кабинета из фикстуры.
async fn client_database(fixture: &Value) -> TestDb {
    let db = database(fixture).await;
    sqlx::query("INSERT INTO client_app_accounts (id, phone_digits, created_at) VALUES ($1, '79990001122', now())")
        .bind(uuid(fixture, "accountId"))
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO client_app_sessions (id, account_id, platform, created_at, last_seen_at, refresh_jti, rotated_at)
         VALUES ($1, $2, 'WEB', now(), now(), gen_random_uuid(), now())",
    )
    .bind(uuid(fixture, "clientSessionId"))
    .bind(uuid(fixture, "accountId"))
    .execute(&db.pool)
    .await
    .unwrap();
    db
}

#[tokio::test]
async fn kotlin_client_token_is_accepted_in_cookie_and_header() {
    let fixture = fixture();
    let db = client_database(&fixture).await;
    let app = app(state(&fixture, &db));
    let token = text(&fixture, "clientToken");
    let expected = json!({
        "accountId": text(&fixture, "accountId"),
        "sessionId": text(&fixture, "clientSessionId"),
        "lang": "ru",
    });
    let cookie = format!("client_app_access_token={token}");
    let header = format!("Bearer {token}");
    for auth in [
        ("cookie", cookie.as_str()),
        ("authorization", header.as_str()),
    ] {
        let (status, body) = call(&app, "/client", &[auth]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap(), expected);
    }

    for key in ["clientRefreshToken", "employeeToken"] {
        let header = format!("Bearer {}", text(&fixture, key));
        unauthorized(call(&app, "/client", &[("authorization", &header)]).await);
    }

    sqlx::query("DELETE FROM client_app_sessions WHERE id = $1")
        .bind(uuid(&fixture, "clientSessionId"))
        .execute(&db.pool)
        .await
        .unwrap();
    unauthorized(call(&app, "/client", &[("cookie", &cookie)]).await);
}

#[tokio::test]
async fn client_profile_requires_connected_access() {
    let fixture = fixture();
    let db = client_database(&fixture).await;
    let org = OrgId(uuid(&fixture, "orgId"));
    let client = ClientId::generate();
    sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Ученик', 'MALE')")
        .bind(client)
        .bind(org)
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO client_app_access (id, org_id, client_id, phone_digits, status, invited_at, status_changed_at)
         VALUES (gen_random_uuid(), $1, $2, '79990001122', 'CONNECTED', now(), now())",
    )
    .bind(org)
    .bind(client)
    .execute(&db.pool)
    .await
    .unwrap();
    let account = ClientAccountCtx {
        account_id: uuid(&fixture, "accountId").into(),
        session_id: uuid(&fixture, "clientSessionId").into(),
        lang: Lang::En,
    };
    let mut conn = db.pool.acquire().await.unwrap();

    let disabled = client_profile(&mut conn, &account, org, client)
        .await
        .unwrap_err();
    assert_eq!(disabled.code(), "CLIENT_NOT_FOUND");
    assert_eq!(disabled.to_string(), "CLIENT_NOT_FOUND: Client not found");

    sqlx::query("UPDATE organizations SET client_app_enabled = true WHERE id = $1")
        .bind(org)
        .execute(&db.pool)
        .await
        .unwrap();
    let profile = client_profile(&mut conn, &account, org, client)
        .await
        .unwrap();
    assert_eq!((profile.org_id, profile.client_id), (org, client));
    assert_eq!(profile.lang, Lang::En);

    let foreign = client_profile(&mut conn, &account, org, ClientId::generate())
        .await
        .unwrap_err();
    assert_eq!(foreign.code(), "CLIENT_NOT_FOUND");
}

/// Ответ полного приложения [app] на запрос [method] [path] с заголовками [headers] и JSON-телом [body]:
/// статус, строки `Set-Cookie` и тело.
async fn send(
    app: &Router,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, Vec<String>, Value) {
    let request = headers
        .iter()
        .fold(
            Request::builder().method(method).uri(path),
            |request, (name, value)| request.header(*name, *value),
        )
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let cookies = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .collect();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    (status, cookies, body)
}

/// Код ошибки ответа [body].
fn code(body: &Value) -> &str {
    body["code"].as_str().unwrap_or_default()
}

/// Claim `jti` refresh токена Kotlin из [fixture].
fn kotlin_refresh_jti(fixture: &Value) -> Uuid {
    let token = text(fixture, "employeeRefreshToken");
    let payload = token.split('.').nth(1).unwrap();
    let claims: Value =
        serde_json::from_slice(&Base64UrlUnpadded::decode_vec(payload).unwrap()).unwrap();
    claims["jti"].as_str().unwrap().parse().unwrap()
}

/// Cookie [cookies] выдачи токенов из тела [body] — запись Ktor; без `Secure` в отладочной сборке.
fn assert_token_cookies(cookies: &[String], body: &Value) {
    assert_eq!(
        cookies,
        [
            format!(
                "access_token={}; Max-Age=900; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
                body["accessToken"].as_str().unwrap()
            ),
            format!(
                "refresh_token={}; Max-Age=2592000; Path=/api/auth/refresh-token; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
                body["refreshToken"].as_str().unwrap()
            ),
        ]
    );
}

#[test]
fn rust_signed_tokens_equal_kotlin_tokens() {
    let fixture = fixture();
    let jwt = Jwt::new(&text(&fixture, "jwtSecret"));
    let user = AuthUser {
        id: UserId(uuid(&fixture, "userId")),
        org_id: OrgId(uuid(&fixture, "orgId")),
        branch_id: BranchId(uuid(&fixture, "branchId")),
        employee_id: EmployeeId(uuid(&fixture, "employeeId")),
        username: text(&fixture, "username"),
    };
    let session = IssuedSession {
        id: AuthSessionId(uuid(&fixture, "sessionId")),
        refresh_jti: kotlin_refresh_jti(&fixture),
    };
    assert_eq!(
        jwt.access_token(
            &user,
            session.id,
            Timestamp::from_second(4_950_149_103).unwrap()
        ),
        text(&fixture, "employeeToken")
    );
    assert_eq!(
        jwt.refresh_token(
            user.id,
            user.branch_id,
            &session,
            Timestamp::from_second(2_111_909_103).unwrap()
        ),
        text(&fixture, "employeeRefreshToken")
    );
}

#[tokio::test]
async fn kotlin_refresh_token_rotates_in_rust_and_stale_one_revokes_session() {
    let fixture = fixture();
    let db = database(&fixture).await;
    sqlx::query("UPDATE auth_sessions SET refresh_jti = $1")
        .bind(kotlin_refresh_jti(&fixture))
        .execute(&db.pool)
        .await
        .unwrap();
    let app = server::app(state(&fixture, &db));
    let kotlin = text(&fixture, "employeeRefreshToken");
    let cookie = format!("refresh_token={kotlin}");
    let (status, cookies, body) = send(
        &app,
        "POST",
        "/api/auth/refresh-token",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_token_cookies(&cookies, &body);
    let bearer = format!("Bearer {}", body["accessToken"].as_str().unwrap());
    let (status, _, branches) = send(
        &app,
        "GET",
        "/api/auth/my-branches",
        &[("authorization", bearer.as_str())],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        branches["branches"][0]["id"].as_str(),
        Some(text(&fixture, "branchId").as_str())
    );
    let replay = [("x-refresh-token", kotlin.as_str())];
    let (status, _, _) = send(&app, "POST", "/api/auth/refresh-token", &replay, None).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "прежний токен принимается в окне гонки"
    );
    sqlx::query("UPDATE auth_sessions SET rotated_at = rotated_at - interval '2 minutes'")
        .execute(&db.pool)
        .await
        .unwrap();
    let (status, _, body) = send(&app, "POST", "/api/auth/refresh-token", &replay, None).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "SESSION_REVOKED")
    );
    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0, "устаревший токен завершает сессию");
    let access = text(&fixture, "employeeToken");
    let invalid: [&[(&str, &str)]; 3] = [
        &[],
        &[("x-refresh-token", "garbage")],
        &[("x-refresh-token", access.as_str())],
    ];
    for headers in invalid {
        let (status, _, body) = send(&app, "POST", "/api/auth/refresh-token", headers, None).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::BAD_REQUEST, "INVALID_REFRESH_TOKEN")
        );
    }
}

/// Тело входа владельца фикстуры с паролем [password] в филиал [branch].
fn login(password: &str, branch: &str) -> Value {
    json!({ "username": "owner@example.com", "password": password, "branchId": branch })
}

/// Вторая организация с филиалом [branch] в базе [db].
async fn foreign_branch(db: &TestDb, branch: &str) {
    sqlx::query(
        "WITH org AS (INSERT INTO organizations (id, name, currency) VALUES (gen_random_uuid(), 'Чужая', 'RUB') RETURNING id)
         INSERT INTO branches (id, org_id, name) SELECT $1::uuid, id, 'Чужой' FROM org",
    )
    .bind(branch)
    .execute(&db.pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn login_issues_tokens_and_refuses_wrong_password_foreign_branch_and_blocked() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let foreign = "01a24aab-d0c8-761c-ab79-fb32c2ce0000";
    foreign_branch(&db, foreign).await;
    let app = server::app(state(&fixture, &db));
    let password = text(&fixture, "password");
    let branch = text(&fixture, "branchId");

    let (status, cookies, body) = send(
        &app,
        "POST",
        "/api/auth/login",
        &[("user-agent", "Test/1.0"), ("x-forwarded-for", "10.0.0.5")],
        Some(login(&password, &branch)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_token_cookies(&cookies, &body);
    let audit: (String, Option<String>) =
        sqlx::query_as("SELECT action_type, ip_address FROM audit_logs")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(audit, ("auth_login".into(), Some("10.0.0.5".into())));

    let (status, cookies, body) = send(
        &app,
        "POST",
        "/api/auth/login",
        &[],
        Some(login(&password, foreign)),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "BRANCH_ACCESS_DENIED")
    );
    assert!(cookies.is_empty());

    let (status, _, body) = send(
        &app,
        "POST",
        "/api/auth/login",
        &[],
        Some(login("wrong", &branch)),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "USER_NOT_FOUND")
    );
    let failures: i32 = sqlx::query_scalar(
        "SELECT failed_count FROM login_failures WHERE login = 'owner@example.com'",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        failures, 1,
        "неудача засчитана, хотя транзакция входа откатилась"
    );

    sqlx::query("UPDATE employees SET blocked_at = '2026-01-01T00:00:00Z'")
        .execute(&db.pool)
        .await
        .unwrap();
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/auth/login",
        &[],
        Some(login(&password, &branch)),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "USER_NOT_FOUND")
    );
}

#[tokio::test]
async fn ten_wrong_passwords_lock_login_even_with_the_right_one() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let app = server::app(state(&fixture, &db));
    let branch = text(&fixture, "branchId");
    for _ in 0..10 {
        let (_, _, body) = send(
            &app,
            "POST",
            "/api/auth/login",
            &[],
            Some(login("wrong", &branch)),
        )
        .await;
        assert_eq!(code(&body), "USER_NOT_FOUND");
    }
    let credentials =
        json!({ "username": "owner@example.com", "password": text(&fixture, "password") });
    let (status, _, body) = send(&app, "POST", "/api/auth/branches", &[], Some(credentials)).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "LOGIN_TEMPORARILY_LOCKED")
    );
}

#[tokio::test]
async fn branches_switch_branch_sessions_and_logout() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let second = "01a24aab-d0c8-761c-ab79-fb32c2ce0001";
    let foreign = "01a24aab-d0c8-761c-ab79-fb32c2ce0002";
    foreign_branch(&db, foreign).await;
    sqlx::query(
        "WITH branch AS (INSERT INTO branches (id, org_id, name) VALUES ($1::uuid, $2, 'Север') RETURNING id)
         INSERT INTO employee_branches (employee_id, branch_id) SELECT $3, id FROM branch",
    )
    .bind(second)
    .bind(uuid(&fixture, "orgId"))
    .bind(uuid(&fixture, "employeeId"))
    .execute(&db.pool)
    .await
    .unwrap();
    let app = server::app(state(&fixture, &db));
    let credentials =
        json!({ "username": "owner@example.com", "password": text(&fixture, "password") });
    let (status, _, body) = send(&app, "POST", "/api/auth/branches", &[], Some(credentials)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["branches"].as_array().unwrap().len(), 2);

    let kotlin = format!("Bearer {}", text(&fixture, "employeeToken"));
    let auth = [("authorization", kotlin.as_str())];
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/auth/switch-branch",
        &auth,
        Some(json!({ "branchId": foreign })),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "BRANCH_ACCESS_DENIED")
    );
    let (status, cookies, body) = send(
        &app,
        "POST",
        "/api/auth/switch-branch",
        &auth,
        Some(json!({ "branchId": second })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_token_cookies(&cookies, &body);
    let switched = format!("Bearer {}", body["accessToken"].as_str().unwrap());
    let auth = [("authorization", switched.as_str())];

    let (status, _, body) = send(
        &app,
        "POST",
        "/api/auth/sessions/terminate",
        &auth,
        Some(json!({ "sessionId": text(&fixture, "sessionId") })),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CANNOT_TERMINATE_CURRENT_SESSION")
    );
    let (status, _, body) = send(&app, "GET", "/api/auth/sessions", &auth, None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, cookies, _) = send(&app, "POST", "/api/auth/logout", &auth, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        cookies,
        [
            "access_token=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
            "refresh_token=; Max-Age=0; Path=/api/auth/refresh-token; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
        ]
    );
    let (status, _, _) = send(&app, "GET", "/api/auth/my-branches", &auth, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "сессия завершена выходом");
}

/// Тело регистрации школы с владельцем [login].
fn sign_up(login: &str) -> Value {
    json!({
        "companyName": "Школа", "userName": "Ада", "login": login, "password": "secret",
        "timezone": "Europe/Moscow", "currency": "RUB",
    })
}

#[tokio::test]
async fn sign_up_issues_working_tokens_without_demo_data() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    let app = server::app(state(&fixture, &db));
    let request = Some(sign_up("new@example.com"));
    let (status, cookies, body) =
        send(&app, "POST", "/api/auth/sign-up", &[], request.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_token_cookies(&cookies, &body);
    let cookie = format!("access_token={}", body["accessToken"].as_str().unwrap());
    let (status, _, branches) = send(
        &app,
        "GET",
        "/api/auth/my-branches",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(branches["branches"][0]["name"].as_str(), Some("Основной"));
    let (_, _, me) = send(
        &app,
        "GET",
        "/api/auth/me",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(me["demo"], json!(false));
    assert_eq!(
        counts(&db, &["clients", "groups", "branches", "halls"]).await,
        [0, 0, 1, 1]
    );
    let (status, _, body) = send(&app, "POST", "/api/auth/sign-up", &[], request).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "USER_ALREADY_REGISTERED")
    );
}

/// Число строк таблиц [tables].
async fn counts<const N: usize>(db: &TestDb, tables: &[&str; N]) -> [i64; N] {
    let mut result = [0; N];
    for (n, table) in result.iter_mut().zip(tables) {
        *n = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}"))
            .fetch_one(&db.pool)
            .await
            .unwrap();
    }
    result
}

#[tokio::test]
async fn default_process_activation_failure_rolls_back_sign_up() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    sqlx::query(
        "ALTER TABLE business_process_bindings ADD CONSTRAINT test_reject_activation
         CHECK (active_version_id IS NULL)",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let app = server::app(state(&fixture, &db));
    let request = Some(sign_up("new@example.com"));
    let (status, cookies, _) = send(&app, "POST", "/api/auth/sign-up", &[], request).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(cookies.is_empty());
    assert_eq!(
        counts(
            &db,
            &[
                "organizations",
                "users",
                "employees",
                "org_emails",
                "user_email_verifications",
                "audit_logs",
                "business_processes",
                "business_process_versions",
                "business_process_bindings",
            ]
        )
        .await,
        [0; 9]
    );
}

/// Состояние демо-экземпляра над базой [db].
fn demo_state(fixture: &Value, db: &TestDb) -> Arc<AppState> {
    let mut state = state(fixture, db);
    Arc::get_mut(&mut state).unwrap().demo = true;
    state
}

#[tokio::test]
async fn demo_sign_up_fills_organization_and_issues_working_tokens() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    let app = server::app(demo_state(&fixture, &db));
    let request = Some(sign_up("demo@example.com"));
    let (status, cookies, body) = send(&app, "POST", "/api/auth/sign-up", &[], request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_token_cookies(&cookies, &body);
    let cookie = format!("access_token={}", body["accessToken"].as_str().unwrap());
    let (status, _, me) = send(
        &app,
        "GET",
        "/api/auth/me",
        &[("cookie", cookie.as_str())],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(
        (me["demo"].clone(), me["isOwner"].clone()),
        (json!(true), json!(true))
    );
    let (status, _, clients) = send(
        &app,
        "POST",
        "/api/clients/list",
        &[("cookie", cookie.as_str())],
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{clients}");
    assert!(clients["total"].as_i64().unwrap() > 0, "{clients}");
    let [orgs, clients, sales, branches] =
        counts(&db, &["organizations", "clients", "sales", "branches"]).await;
    assert_eq!((orgs, clients, branches), (1, 60, 2));
    assert!(sales > 0);
    assert_eq!(
        counts(&db, &["business_processes", "business_process_versions"]).await,
        [1, 1]
    );
    let completed: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE status = 'completed'")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(completed > 0);
}

#[tokio::test]
async fn demo_fill_failure_rejects_whole_sign_up() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    sqlx::raw_sql(
        "CREATE FUNCTION boom() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'boom'; END $$;
         CREATE TRIGGER boom BEFORE INSERT ON tasks FOR EACH ROW EXECUTE FUNCTION boom();",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    let app = server::app(demo_state(&fixture, &db));
    let request = Some(sign_up("demo@example.com"));
    let (status, _, _) = send(&app, "POST", "/api/auth/sign-up", &[], request).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        counts(&db, &["organizations", "users", "org_emails", "clients"]).await,
        [0, 0, 0, 0]
    );
}

#[tokio::test]
async fn anonymous_routes_answer_without_token_and_others_need_one() {
    let fixture = fixture();
    let db = database(&fixture).await;
    let app = server::app(state(&fixture, &db));
    let email = Some(json!({ "email": "owner@example.com" }));
    let (status, _, body) = send(&app, "POST", "/api/auth/forgot-password", &[], email).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let emails: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM org_emails")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(emails, 1);
    let reset = Some(json!({ "token": "x", "newPassword": "new" }));
    let (status, _, body) = send(&app, "POST", "/api/auth/reset-password", &[], reset).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "INVALID_PASSWORD_RESET")
    );
    let confirm = Some(json!({ "token": "x" }));
    let (status, _, body) = send(&app, "POST", "/api/auth/confirm-email", &[], confirm).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    for (method, path) in [
        ("POST", "/api/auth/logout"),
        ("GET", "/api/auth/my-branches"),
        ("GET", "/api/auth/sessions"),
        ("POST", "/api/auth/sessions/terminate"),
        ("POST", "/api/auth/sessions/terminate-others"),
        ("POST", "/api/auth/switch-branch"),
    ] {
        let (status, _, _) = send(&app, method, path, &[], None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
}

// ---- Вход в кабинет клиента (`ClientAppAuthApi`, задача 13.2) ----

/// Отправитель кодов теста: запоминает отправленные коды или отвечает «номер без Telegram» при [undeliverable].
struct RecordingSender {
    /// Отправленные коды.
    codes: Mutex<Vec<String>>,
    /// Отвечать ли `Undeliverable`.
    undeliverable: bool,
}

impl VerificationCodeSender for RecordingSender {
    fn send<'a>(
        &'a self,
        _: &'a PhoneDigits,
        code: &'a VerificationCode,
    ) -> ProviderFuture<'a, Result<(), CodeDeliveryError>> {
        Box::pin(async move {
            if self.undeliverable {
                return Err(CodeDeliveryError::Undeliverable);
            }
            self.codes.lock().unwrap().push(code.as_str().to_owned());
            Ok(())
        })
    }
}

/// Проверка звонком теста: запускается всегда, звонок подтверждён.
struct ConfirmedCall;

impl CallCheck for ConfirmedCall {
    fn start<'a>(
        &'a self,
        _: &'a PhoneDigits,
        _: Option<&'a str>,
    ) -> ProviderFuture<'a, CallCheckStart> {
        Box::pin(async {
            CallCheckStart::Started {
                check_id: "check-1".into(),
                call_phone: "78005000000".into(),
                call_phone_html: None,
            }
        })
    }

    fn status<'a>(&'a self, _: &'a str) -> ProviderFuture<'a, CallCheckStatus> {
        Box::pin(async { CallCheckStatus::Confirmed })
    }
}

/// Кабинет с организацией «Динамо», где номер [`MOM`] приглашён, приложение с отправителем [sender], проверкой
/// звонком [`ConfirmedCall`] и ценами входа 1,50 ₽ за код и 2 ₽ за звонок.
async fn cabinet(sender: Arc<RecordingSender>) -> (ClientAppFixture, OrgId, Router) {
    let fixture = ClientAppFixture::new().await;
    let org = fixture.org("Динамо", true).await;
    fixture.client(org, MOM, Some("INVITED"), "Иван").await;
    let config = Config::from_lookup(|name| {
        (name == "JWT_SECRET").then(|| "client-app-test-secret-0123456789abcdef".to_owned())
    })
    .unwrap();
    let mut state = AppState::new(&config, fixture.db.pool.clone()).unwrap();
    state.code_sender = sender;
    state.call_check = Arc::new(ConfirmedCall);
    state.client_app.telegram_price = Money::new(150, Currency::Rub);
    state.client_app.call_price = Money::new(200, Currency::Rub);
    let app = server::app(Arc::new(state));
    (fixture, org, app)
}

/// Отправитель, запоминающий коды.
fn recording() -> Arc<RecordingSender> {
    Arc::new(RecordingSender {
        codes: Mutex::default(),
        undeliverable: false,
    })
}

/// Исход доставки последнего кода номера после фоновой отправки (ждёт до 5 секунд).
async fn delivered(db: &TestDb) -> String {
    for _ in 0..100 {
        let outcome: String = sqlx::query_scalar(
            "SELECT outcome FROM client_app_codes ORDER BY created_at DESC, id DESC LIMIT 1",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        if outcome != "PENDING" {
            return outcome;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("код не доставлен");
}

/// Списания организации [org] за вход, в копейках по возрастанию.
async fn charges(db: &TestDb, org: OrgId) -> Vec<i64> {
    sqlx::query_scalar(
        "SELECT (-amount * 100)::bigint FROM org_balance_journal
         WHERE org_id = $1 AND operation_type = 'login_verification' ORDER BY amount DESC",
    )
    .bind(org)
    .fetch_all(&db.pool)
    .await
    .unwrap()
}

/// Запрашивает код на [`MOM`] и возвращает его после доставки отправителем [sender].
async fn requested_code(
    app: &Router,
    fixture: &ClientAppFixture,
    sender: &RecordingSender,
) -> String {
    let phone = Some(json!({ "phone": MOM }));
    let (status, _, body) =
        send(app, "POST", "/api/client-app/auth/request-code", &[], phone).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["sent"], json!(true), "{body}");
    assert_eq!(delivered(&fixture.db).await, "SENT");
    sender.codes.lock().unwrap().last().unwrap().clone()
}

/// Тело входа по коду [code] с принятой версией условий [terms].
fn code_login(code: &str, terms: Option<&str>) -> Option<Value> {
    Some(json!({ "phone": MOM, "code": code, "acceptedTermsVersion": terms }))
}

/// Версия условий кабинета.
const TERMS: &str = "2026-11-26";

/// Cookie кабинета [cookies] после входа: значения access и refresh токенов; проверяет запись Ktor.
fn client_cookies(cookies: &[String]) -> (String, String) {
    assert_eq!(cookies.len(), 2, "{cookies:?}");
    let value = |cookie: &str, name: &str, tail: &str| -> String {
        let rest = cookie.strip_prefix(&format!("{name}=")).unwrap();
        let (value, attributes) = rest.split_once("; ").unwrap();
        assert_eq!(attributes, tail);
        assert!(!value.is_empty());
        value.to_owned()
    };
    (
        value(
            &cookies[0],
            "client_app_access_token",
            "Max-Age=900; Path=/api/client-app; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
        ),
        value(
            &cookies[1],
            "client_app_refresh_token",
            "Max-Age=5184000; Path=/api/client-app/auth/refresh; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
        ),
    )
}

/// Cookie выхода: оба токена стёрты.
fn cleared_cookies(cookies: &[String]) {
    assert_eq!(
        cookies,
        [
            "client_app_access_token=; Max-Age=0; Path=/api/client-app; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
            "client_app_refresh_token=; Max-Age=0; Path=/api/client-app/auth/refresh; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING",
        ]
    );
}

#[test]
fn rust_signed_client_tokens_equal_kotlin_tokens() {
    let fixture = fixture();
    let jwt = Jwt::new(&text(&fixture, "jwtSecret"));
    let account = ClientAppAccountId(uuid(&fixture, "accountId"));
    let session = IssuedClientAppSession {
        id: ClientAppSessionId(uuid(&fixture, "clientSessionId")),
        refresh_jti: client_refresh_jti(&fixture),
    };
    assert_eq!(
        jwt.client_access_token(
            account,
            session.id,
            Timestamp::from_second(4_950_149_103).unwrap()
        ),
        text(&fixture, "clientToken")
    );
    assert_eq!(
        jwt.client_refresh_token(
            account,
            &session,
            Timestamp::from_second(2_111_909_103).unwrap()
        ),
        text(&fixture, "clientRefreshToken")
    );
}

/// Claim `jti` refresh токена кабинета Kotlin из [fixture].
fn client_refresh_jti(fixture: &Value) -> Uuid {
    let token = text(fixture, "clientRefreshToken");
    let payload = token.split('.').nth(1).unwrap();
    let claims: Value =
        serde_json::from_slice(&Base64UrlUnpadded::decode_vec(payload).unwrap()).unwrap();
    claims["jti"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn kotlin_client_refresh_token_rotates_in_rust_and_stale_one_revokes_session() {
    let fixture = fixture();
    let db = client_database(&fixture).await;
    sqlx::query("UPDATE client_app_sessions SET refresh_jti = $1")
        .bind(client_refresh_jti(&fixture))
        .execute(&db.pool)
        .await
        .unwrap();
    let app = server::app(state(&fixture, &db));
    let kotlin = text(&fixture, "clientRefreshToken");
    let cookie = format!("client_app_refresh_token={kotlin}");
    let refresh = "/api/client-app/auth/refresh";
    let (status, cookies, body) = send(&app, "POST", refresh, &[("cookie", &cookie)], None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (access, _) = client_cookies(&cookies);
    let access = format!("client_app_access_token={access}");
    let (status, _, sessions) = send(
        &app,
        "GET",
        "/api/client-app/sessions",
        &[("cookie", &access)],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sessions}");
    assert_eq!(sessions["phone"], json!("79990001122"));
    assert_eq!(sessions["sessions"][0]["current"], json!(true));

    let mobile = "/api/client-app/auth/mobile/refresh";
    let replay = Some(json!({ "refreshToken": kotlin }));
    let (status, _, body) = send(&app, "POST", mobile, &[], replay.clone()).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "прежний токен принимается в окне гонки"
    );
    assert!(body["accessToken"].is_string() && body["refreshToken"].is_string());
    sqlx::query("UPDATE client_app_sessions SET rotated_at = rotated_at - interval '2 minutes'")
        .execute(&db.pool)
        .await
        .unwrap();
    let (status, _, _) = send(&app, "POST", mobile, &[], replay).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM client_app_sessions")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0, "устаревший токен завершает сеанс");

    for token in [
        "garbage",
        &text(&fixture, "clientToken"),
        &text(&fixture, "employeeRefreshToken"),
    ] {
        let body = Some(json!({ "refreshToken": token }));
        let (status, _, _) = send(&app, "POST", mobile, &[], body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token}");
    }
    let (status, _, _) = send(&app, "POST", refresh, &[], None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn code_login_needs_terms_then_signs_in_once_and_charges_the_payer() {
    let sender = recording();
    let (fixture, org, app) = cabinet(sender.clone()).await;
    let login = "/api/client-app/auth/login";
    let phone = Some(json!({ "phone": MOM }));
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/client-app/auth/request-code",
        &[],
        phone.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({ "sent": true, "retryAfterSeconds": 60, "termsVersion": TERMS })
    );
    assert_eq!(delivered(&fixture.db).await, "SENT");
    let otp = sender.codes.lock().unwrap()[0].clone();
    assert_eq!(charges(&fixture.db, org).await, [150]);

    let (status, _, body) = send(
        &app,
        "POST",
        "/api/client-app/auth/request-code",
        &[],
        phone,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["sent"], json!(false), "лимит частоты");
    assert!(body["retryAfterSeconds"].as_i64().unwrap() > 0);

    let wrong = if otp == "000000" { "111111" } else { "000000" };
    let (status, _, body) = send(&app, "POST", login, &[], code_login(wrong, Some(TERMS))).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_WRONG")
    );
    let (status, _, body) = send(&app, "POST", login, &[], code_login(&otp, None)).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CLIENT_APP_TERMS_REQUIRED")
    );
    let (status, cookies, body) = send(
        &app,
        "POST",
        login,
        &[(
            "user-agent",
            "Mozilla/5.0 (iPhone) Version/17.0 Mobile Safari/604.1",
        )],
        code_login(&otp, Some(TERMS)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    client_cookies(&cookies);
    let (status, _, body) = send(&app, "POST", login, &[], code_login(&otp, Some(TERMS))).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_EXPIRED")
    );
    let (platform, user_agent): (String, Option<String>) =
        sqlx::query_as("SELECT platform, user_agent FROM client_app_sessions")
            .fetch_one(&fixture.db.pool)
            .await
            .unwrap();
    assert_eq!(platform, "WEB");
    assert!(user_agent.unwrap().contains("iPhone"));
    assert_eq!(
        charges(&fixture.db, org).await,
        [150],
        "вход по коду не списывает повторно"
    );
}

#[tokio::test]
async fn five_wrong_codes_burn_the_code_and_undeliverable_is_free() {
    let sender = recording();
    let (fixture, org, app) = cabinet(sender.clone()).await;
    let otp = requested_code(&app, &fixture, &sender).await;
    let wrong = if otp == "000000" { "111111" } else { "000000" };
    let login = "/api/client-app/auth/login";
    for _ in 0..5 {
        let (status, _, body) =
            send(&app, "POST", login, &[], code_login(wrong, Some(TERMS))).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_WRONG")
        );
    }
    let (status, _, body) = send(&app, "POST", login, &[], code_login(&otp, Some(TERMS))).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_EXPIRED")
    );
    let (status, _, body) = send(&app, "POST", login, &[], code_login("12345", Some(TERMS))).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "INVALID_VERIFICATION_CODE")
    );

    let undeliverable = Arc::new(RecordingSender {
        codes: Mutex::default(),
        undeliverable: true,
    });
    let (fixture, org_without_telegram, app) = cabinet(undeliverable).await;
    let phone = Some(json!({ "phone": MOM }));
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/client-app/auth/request-code",
        &[],
        phone,
    )
    .await;
    assert_eq!(
        (status, &body["sent"]),
        (StatusCode::OK, &json!(true)),
        "ответ не зависит от доставки"
    );
    assert_eq!(delivered(&fixture.db).await, "UNDELIVERABLE");
    assert!(charges(&fixture.db, org_without_telegram).await.is_empty());
    assert_ne!(org, org_without_telegram);
}

#[tokio::test]
async fn call_login_charges_once_and_mobile_sessions_are_managed() {
    let (fixture, org, app) = cabinet(recording()).await;
    let phone = Some(json!({ "phone": MOM }));
    let (status, _, body) = send(
        &app,
        "POST",
        "/api/client-app/auth/request-call",
        &[],
        phone,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let secret = body["callSecret"].as_str().unwrap().to_owned();
    assert_eq!(
        body,
        json!({
            "started": true, "retryAfterSeconds": 60, "callPhone": "78005000000", "callPhoneHtml": null,
            "expiresInSeconds": 300, "termsVersion": TERMS, "callSecret": secret,
        })
    );
    let mobile = "/api/client-app/auth/mobile/login";
    for stranger in [
        json!({ "phone": MOM, "acceptedTermsVersion": TERMS }),
        json!({ "phone": MOM, "acceptedTermsVersion": TERMS, "callSecret": "выдуманный" }),
    ] {
        let (status, _, body) = send(&app, "POST", mobile, &[], Some(stranger)).await;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_EXPIRED")
        );
    }
    let call_login =
        Some(json!({ "phone": MOM, "acceptedTermsVersion": TERMS, "callSecret": secret }));
    let (status, cookies, tokens) = send(&app, "POST", mobile, &[], call_login.clone()).await;
    assert_eq!(status, StatusCode::OK, "{tokens}");
    assert!(cookies.is_empty(), "мобильный вход отдаёт токены телом");
    assert_eq!(charges(&fixture.db, org).await, [200]);
    let (status, _, body) = send(&app, "POST", mobile, &[], call_login).await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CLIENT_APP_CODE_EXPIRED")
    );

    let bearer = format!("Bearer {}", tokens["accessToken"].as_str().unwrap());
    let auth = [("authorization", bearer.as_str())];
    let other = ClientAppSessionId::generate();
    sqlx::query(
        "INSERT INTO client_app_sessions (id, account_id, platform, created_at, last_seen_at, refresh_jti, rotated_at)
         SELECT $1, account_id, 'WEB', created_at, last_seen_at, gen_random_uuid(), rotated_at FROM client_app_sessions",
    )
    .bind(other)
    .execute(&fixture.db.pool)
    .await
    .unwrap();
    let (status, _, sessions) = send(&app, "GET", "/api/client-app/sessions", &auth, None).await;
    assert_eq!(status, StatusCode::OK, "{sessions}");
    assert_eq!(sessions["phone"], json!(MOM_DIGITS));
    assert_eq!(sessions["sessions"].as_array().unwrap().len(), 2);
    let current = sessions["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|it| it["current"] == json!(true))
        .unwrap()["id"]
        .clone();
    let terminate = "/api/client-app/sessions/terminate";
    let (status, _, body) = send(
        &app,
        "POST",
        terminate,
        &auth,
        Some(json!({ "sessionId": current })),
    )
    .await;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::BAD_REQUEST, "CANNOT_TERMINATE_CURRENT_SESSION")
    );
    let (status, _, _) = send(
        &app,
        "POST",
        terminate,
        &auth,
        Some(json!({ "sessionId": other })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = send(
        &app,
        "POST",
        "/api/client-app/sessions/terminate-others",
        &auth,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, _, sessions) = send(&app, "GET", "/api/client-app/sessions", &auth, None).await;
    assert_eq!(sessions["sessions"].as_array().unwrap().len(), 1);

    let (status, cookies, _) =
        send(&app, "POST", "/api/client-app/account/delete", &auth, None).await;
    assert_eq!(status, StatusCode::OK);
    cleared_cookies(&cookies);
    let (status, _, _) = send(&app, "GET", "/api/client-app/sessions", &auth, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "аккаунт удалён");
}

#[tokio::test]
async fn logout_clears_cookies_and_ends_session() {
    let sender = recording();
    let (fixture, _, app) = cabinet(sender.clone()).await;
    let otp = requested_code(&app, &fixture, &sender).await;
    let (status, cookies, _) = send(
        &app,
        "POST",
        "/api/client-app/auth/login",
        &[],
        code_login(&otp, Some(TERMS)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (access, refresh) = client_cookies(&cookies);
    let access = format!("client_app_access_token={access}");
    let (status, cookies, _) = send(
        &app,
        "POST",
        "/api/client-app/auth/logout",
        &[("cookie", &access)],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    cleared_cookies(&cookies);
    let (status, _, _) = send(
        &app,
        "GET",
        "/api/client-app/sessions",
        &[("cookie", &access)],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let refresh = format!("client_app_refresh_token={refresh}");
    let (status, _, _) = send(
        &app,
        "POST",
        "/api/client-app/auth/refresh",
        &[("cookie", &refresh)],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for path in [
        "/api/client-app/auth/logout",
        "/api/client-app/account/delete",
        "/api/client-app/sessions/terminate",
        "/api/client-app/sessions/terminate-others",
    ] {
        let (status, _, _) = send(&app, "POST", path, &[], None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
    }
}
