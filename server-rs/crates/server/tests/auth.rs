//! Аутентификация на токенах и хеше, выданных Kotlin-кодом (`fixtures/kotlin_auth.json`, генератор —
//! `fixtures/GenerateRustAuthFixture.kt`): токен принимается в заголовке и в cookie, отозванная сессия и
//! заблокированный сотрудник получают 401 (design.md, D11; задача 3.7).
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use std::sync::Arc;

use athletica_core::auth::{AuthResolver, BranchAccess, ClientAccountCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, OrgId};
use athletica_core::lang::Lang;
use athletica_core::permissions::UserPermission;
use athletica_core::testing::TestDb;
use athletica_core::values::is_kotlin_whitespace;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::request::Parts;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use server::auth::client_profile;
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
