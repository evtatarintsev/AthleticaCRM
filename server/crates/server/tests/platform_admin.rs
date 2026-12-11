//! Граница маршрутизации и транзакционные проверки веб-админки.

#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use api::generated::models::{AdminAuditEntry, AdminOrganization, AdminStats};
use athletica_core::clock::{Clock, TestClock};
use athletica_core::testing::TestDb;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use jiff::{Timestamp, ToSpan};
use jiff_sqlx::ToSqlx;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use server::config::Config;
use server::state::AppState;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

const ORIGIN: &str = "https://admin.example.test";

/// Запрос с учётной записью, уже проверенной прокси.
async fn call(
    router: &Router,
    path: &str,
    json: Option<Value>,
    operator: Option<&str>,
    origin: &str,
) -> (StatusCode, Value) {
    let path = format!("/api/platform-admin/{path}");
    let mut request = Request::builder().uri(path);
    if let Some(operator) = operator {
        request = request.header("X-Platform-Operator", operator);
    }
    let request = match json {
        Some(body) => request
            .method("POST")
            .header("Origin", origin)
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string())),
        None => request.body(Body::empty()),
    }
    .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// JSON успешного ответа.
fn value<T: DeserializeOwned>((status, body): (StatusCode, Value)) -> T {
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_value(body).unwrap()
}

/// Запрос доверенного оператора.
async fn admin(router: &Router, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    call(router, path, body, Some("olga"), ORIGIN).await
}

/// Маршруты админки со стендовыми часами.
fn router(db: &TestDb, clock: Arc<dyn Clock>) -> Router {
    server::platform_admin::app(db.pool.clone(), clock, ORIGIN.parse().unwrap(), vec![7; 32])
}

#[tokio::test]
async fn separate_router_requires_identity_before_reading_the_body() {
    let db = PgPoolOptions::new()
        .connect_lazy("postgres://localhost/unused")
        .unwrap();
    let state = AppState::new(&Config::from_lookup(|_| None).unwrap(), db.clone()).unwrap();
    let public = server::app(Arc::new(state));
    let private = server::platform_admin::app(
        db,
        Arc::new(TestClock::new()),
        ORIGIN.parse().unwrap(),
        vec![7; 32],
    );
    assert_eq!(admin(&public, "stats", None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        admin(&public, "events/retry", Some(json!({}))).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&private, "events/retry", Some(json!({})), None, ORIGIN)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn stats_include_the_thirty_day_boundary_and_share_negative_filter() {
    let db = TestDb::new().await.unwrap();
    struct FixedClock(Timestamp);
    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            self.0
        }
    }
    let start: Timestamp = "2026-03-31T12:00:00Z".parse().unwrap();
    let router = router(&db, Arc::new(FixedClock(start)));
    let initial: AdminStats = value(admin(&router, "stats", None).await);
    assert_eq!((initial.total, initial.recent, initial.negative), (0, 0, 0));

    let mut old = db.ctx().await.unwrap();
    old.employee.is_owner = true;
    db.insert_employee(&old).await.unwrap();
    let new = db.ctx().await.unwrap();
    let boundary = start.checked_sub(720.hours()).unwrap();
    for (id, created) in [
        (old.org_id, boundary.checked_sub(1.second()).unwrap()),
        (new.org_id, boundary),
    ] {
        sqlx::query("UPDATE organizations SET created_at = $1 WHERE id = $2")
            .bind(created.to_sqlx())
            .bind(id)
            .execute(&db.pool)
            .await
            .unwrap();
    }
    let card: AdminOrganization =
        value(admin(&router, &format!("organization?orgId={}", new.org_id), None).await);
    assert_eq!(card.balance, "0");
    assert_eq!(card.owner_login, None);
    let all: Vec<AdminOrganization> =
        value(admin(&router, "organizations?q=%D0%9E%D1%80%D0%B3", None).await);
    assert_eq!(all.len(), 2);
    let login: Vec<AdminOrganization> = value(
        admin(
            &router,
            &format!(
                "organizations?q={}",
                &old.user_id.to_string().to_uppercase()[..12]
            ),
            None,
        )
        .await,
    );
    assert_eq!(login[0].id, old.org_id);
    let by_id: Vec<AdminOrganization> =
        value(admin(&router, &format!("organizations?q={}", new.org_id), None).await);
    assert_eq!(by_id.len(), 1);
    assert_eq!(by_id[0].id, new.org_id);

    let negative: Vec<AdminOrganization> =
        value(admin(&router, "organizations?negative=true", None).await);
    assert!(negative.is_empty());
    let mut conn = db.pool.begin().await.unwrap();
    let system = domain::org::system_ctx(&mut conn, old.org_id)
        .await
        .unwrap();
    domain::org_balance::adjust(
        &system,
        &mut conn,
        athletica_core::money::Money::new(-200, system.currency),
        "Тест",
    )
    .await
    .unwrap();
    conn.commit().await.unwrap();
    let stats: AdminStats = value(admin(&router, "stats", None).await);
    assert_eq!((stats.total, stats.recent, stats.negative), (2, 1, 1));
    let negative: Vec<AdminOrganization> =
        value(admin(&router, "organizations?negative=true", None).await);
    assert_eq!(
        negative.iter().map(|org| org.id).collect::<Vec<_>>(),
        [old.org_id]
    );
}

#[tokio::test]
async fn balance_replays_once_and_audit_failure_rolls_back() {
    let db = TestDb::new().await.unwrap();
    let router = router(&db, Arc::new(TestClock::new()));
    let org = db.ctx().await.unwrap().org_id;
    let credit = format!("balance/credit?orgId={org}");
    let debit = format!("balance/debit?orgId={org}");
    let body = json!({"amount":10,"description":"Поддержка","before":"0","currency":"RUB","key":Uuid::now_v7()});
    for endpoint in [&credit, &debit] {
        for amount in [json!(0), json!(-1), json!(1.50)] {
            let mut invalid = body.clone();
            invalid["amount"] = amount;
            assert_eq!(
                admin(&router, endpoint, Some(invalid)).await.0,
                StatusCode::BAD_REQUEST
            );
        }
    }
    let mut blank = body.clone();
    blank["description"] = json!("  ");
    assert_eq!(
        admin(&router, &debit, Some(blank)).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(
            &router,
            &credit,
            Some(body.clone()),
            Some("olga"),
            "https://other.invalid"
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (a, b) = tokio::join!(
        admin(&router, &credit, Some(body.clone())),
        admin(&router, &credit, Some(body.clone())),
    );
    assert_eq!(a, b);
    assert_eq!(a.0, StatusCode::OK);
    assert_eq!(a.1["before"], "0");
    assert_eq!(a.1["after"], "1000");
    assert_eq!(
        admin(&router, &debit, Some(body.clone())).await.1["code"],
        "ADMIN_KEY_CONFLICT"
    );
    let mut stale = body.clone();
    stale["key"] = json!(Uuid::now_v7());
    assert_eq!(
        admin(&router, &credit, Some(stale)).await.1["code"],
        "ADMIN_BALANCE_CHANGED"
    );

    sqlx::query("ALTER TABLE platform_admin_audit ADD CHECK (reason IS NOT NULL OR action != '\"DEBIT\"'::jsonb)")
        .execute(&db.pool).await.unwrap();
    let mut debit_body = body;
    debit_body["key"] = json!(Uuid::now_v7());
    debit_body["before"] = json!("1000");
    debit_body["amount"] = json!(20);
    assert_eq!(
        admin(&router, &debit, Some(debit_body)).await.0,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    let org_card: AdminOrganization =
        value(admin(&router, &format!("organization?orgId={org}"), None).await);
    assert_eq!(org_card.balance, "1000");
    let rows: Vec<AdminAuditEntry> =
        value(admin(&router, &format!("audit?orgId={org}&operator=olga"), None).await);
    assert_eq!(rows.iter().filter(|row| row.succeeded).count(), 1);
    assert!(
        rows.iter()
            .any(|row| row.reason.as_deref() == Some("INTERNAL_ERROR"))
    );
    assert!(
        rows.iter()
            .any(|row| row.reason.as_deref() == Some("ORIGIN_DENIED"))
    );
    assert_eq!(
        rows.iter()
            .find_map(|row| row.adjustment.as_ref())
            .unwrap()
            .after,
        "1000"
    );
}

#[tokio::test]
async fn retry_uses_both_ids_and_counts_current_failures() {
    let db = TestDb::new().await.unwrap();
    let router = router(&db, Arc::new(TestClock::new()));
    let org = db.ctx().await.unwrap().org_id;
    let other = db.ctx().await.unwrap().org_id;
    let event = Uuid::now_v7();
    sqlx::query("INSERT INTO domain_events (id, org_id, event_type, payload, failed_at) VALUES ($1, $2, 'test', '{}', CURRENT_TIMESTAMP)")
        .bind(event).bind(org).execute(&db.pool).await.unwrap();
    let mut wrong = json!({"scope":"EVENT","orgId":other,"eventId":event});
    let (_, preview) = admin(&router, "events/preview", Some(wrong.clone())).await;
    assert_eq!(preview["count"], 0);
    wrong["confirmation"] = preview["confirmation"].clone();
    assert_eq!(
        admin(&router, "events/retry", Some(wrong.clone())).await.1["count"],
        0
    );
    wrong["orgId"] = json!(org);
    assert_eq!(
        admin(&router, "events/retry", Some(wrong.clone())).await.1["code"],
        "ADMIN_RETRY_CONFIRMATION_INVALID"
    );
    let (_, preview) = admin(
        &router,
        "events/preview",
        Some(json!({"scope":"EVENT","orgId":org,"eventId":event})),
    )
    .await;
    assert_eq!(preview["count"], 1);
    wrong["confirmation"] = preview["confirmation"].clone();
    assert_eq!(
        admin(&router, "events/retry", Some(wrong.clone())).await.1["count"],
        1
    );
    assert_eq!(
        admin(&router, "events/retry", Some(wrong)).await.1["count"],
        0
    );
    assert_eq!(
        admin(
            &router,
            "events/retry",
            Some(json!({"scope":"ORGANIZATION","orgId":"invalid","confirmation":""}))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
}

/// Создаёт организацию с минимальным набором данных регистрации.
async fn registered(db: &TestDb, login: &str) -> athletica_core::ids::OrgId {
    use athletica_core::clock::SystemClock;
    use athletica_core::lang::Lang;
    use athletica_core::money::Currency;
    use athletica_core::values::NonBlankName;
    use domain::auth::sign_up::{SignUp, sign_up};

    let mut tx = db.pool.begin().await.unwrap();
    let user = sign_up(
        &mut tx,
        &SignUp {
            company_name: NonBlankName::try_from("Клуб".to_owned()).unwrap(),
            user_name: NonBlankName::try_from("Владелец".to_owned()).unwrap(),
            login: login.to_owned(),
            password: "original-password".to_owned(),
            timezone: "Europe/Moscow".to_owned(),
            currency: Currency::Rub,
        },
        Lang::Ru,
        None,
        SystemClock.now(),
        "https://crm.test",
        &SystemClock,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    user.org_id
}

#[tokio::test]
async fn demo_rejects_cash_only_org_and_serializes_parallel_fills() {
    let db = TestDb::new().await.unwrap();
    let router = router(&db, Arc::new(TestClock::new()));
    let empty = registered(&db, "empty@example.com").await;
    let cash = registered(&db, "cash@example.com").await;
    sqlx::query("INSERT INTO cash_accounts (org_id, name, kind) VALUES ($1, 'Касса', 'cash')")
        .bind(cash)
        .execute(&db.pool)
        .await
        .unwrap();
    let empty_path = format!("organization/seed?orgId={empty}");
    let cash_path = format!("organization/seed?orgId={cash}");
    let rejected = admin(&router, &cash_path, Some(json!({}))).await;
    assert_eq!(rejected.1["code"], "DEMO_ORG_NOT_EMPTY");
    let (a, b) = tokio::join!(
        admin(
            &router,
            &empty_path,
            Some(json!({"profile":"MEDIUM","seed":17}))
        ),
        admin(
            &router,
            &empty_path,
            Some(json!({"profile":"MEDIUM","seed":17}))
        ),
    );
    let (success, rejected) = if a.0 == StatusCode::OK {
        (a, b)
    } else {
        (b, a)
    };
    assert_eq!(rejected.1["code"], "DEMO_ORG_NOT_EMPTY");
    let result: api::generated::models::AdminSeedResult = value(success);
    assert_eq!((result.clients, result.groups), (300, 15));
    assert!(result.sessions > 0 && result.sales > 0);
    let unchanged: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM cash_accounts WHERE org_id = $1),
                (SELECT count(*) FROM clients WHERE org_id = $1),
                (SELECT count(*) FROM groups WHERE org_id = $1)",
    )
    .bind(cash)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(unchanged, (1, 0, 0));
}

#[tokio::test]
async fn malformed_password_attempts_do_not_change_the_hash_or_store_passwords() {
    let db = TestDb::new().await.unwrap();
    let router = router(&db, Arc::new(TestClock::new()));
    registered(&db, "reset@example.com").await;
    let user: api::generated::models::AdminUser =
        value(admin(&router, "user?login=reset%40example.com", None).await);
    let path = format!(
        "user/reset-password?userId={}&login=reset%40example.com",
        user.id
    );
    for (password, confirmation, code) in [
        ("", "", "ADMIN_PASSWORD_EMPTY"),
        (
            "secret-new-password",
            "different",
            "ADMIN_PASSWORD_MISMATCH",
        ),
    ] {
        let response = admin(
            &router,
            &path,
            Some(json!({ "password": password, "confirmation": confirmation })),
        )
        .await;
        assert_eq!(response.1["code"], code);
    }
    let previous: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert!(domain::passwords::password_matches(
        "original-password",
        &previous
    ));
    let wrong = format!(
        "user/reset-password?userId={}&login=missing%40example.com",
        user.id
    );
    let response = admin(
        &router,
        &wrong,
        Some(json!({"password":"secret-new-password","confirmation":"secret-new-password"})),
    )
    .await;
    assert_eq!(response.1["code"], "ADMIN_USER_NOT_FOUND");
    let audit = admin(&router, &format!("audit?user={}", user.id), None).await;
    assert_eq!(audit.1.as_array().unwrap().len(), 3);
    assert!(!audit.1.to_string().contains("secret-new-password"));
    assert!(!audit.1.to_string().contains(&previous));
}

#[tokio::test]
async fn retry_organization_and_platform_exclude_other_states_and_return_zero() {
    let db = TestDb::new().await.unwrap();
    let router = router(&db, Arc::new(TestClock::new()));
    let org = db.ctx().await.unwrap().org_id;
    let other = db.ctx().await.unwrap().org_id;
    for (id, failed) in [(org, true), (org, false), (other, true)] {
        sqlx::query(
            "INSERT INTO domain_events (id, org_id, event_type, payload, failed_at, retry_count)
             VALUES ($1, $2, 'test', '{}', CASE WHEN $3 THEN CURRENT_TIMESTAMP END, 2)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(failed)
        .execute(&db.pool)
        .await
        .unwrap();
    }
    for mut filter in [
        json!({"scope":"ORGANIZATION","orgId":org}),
        json!({"scope":"PLATFORM"}),
    ] {
        let (_, preview) = admin(&router, "events/preview", Some(filter.clone())).await;
        assert_eq!(preview["count"], 1);
        filter["confirmation"] = preview["confirmation"].clone();
        assert_eq!(
            admin(&router, "events/retry", Some(filter.clone())).await.1["count"],
            1
        );
        assert_eq!(
            admin(&router, "events/retry", Some(filter)).await.1["count"],
            0
        );
    }
    let pending: i64 =
        sqlx::query_scalar("SELECT count(*) FROM domain_events WHERE retry_count = 2")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert_eq!(pending, 1);
}
