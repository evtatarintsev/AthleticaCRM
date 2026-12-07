//! Демо-наполнение на эталоне Kotlin (`fixtures/kotlin_demo.json`, генератор — `fixtures/GenerateRustDemoFixture.kt`):
//! то же зерно, профиль и дата дают ту же организацию — справочники, клиенты, расписание, журналы, абонементы,
//! продажи, оплаты, задачи и события совпадают пробами SQL Kotlin (задача 14.2).
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use athletica_core::clock::SystemClock;
use athletica_core::ids::OrgId;
use athletica_core::lang::Lang;
use athletica_core::money::Currency;
use athletica_core::testing::TestDb;
use athletica_core::values::NonBlankName;
use domain::auth::sign_up::{SignUp, sign_up};
use jiff::Timestamp;
use jiff::civil::Date;
use serde_json::Value;
use server::demo::{DemoProfile, DemoRandom, fill, owner_ctx};

/// Эталон Kotlin.
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/kotlin_demo.json")).unwrap()
}

/// Регистрирует организацию в поясе [timezone] и возвращает её идентификатор.
async fn signed_up(db: &TestDb, timezone: &str) -> OrgId {
    let mut tx = db.pool.begin().await.unwrap();
    let request = SignUp {
        company_name: NonBlankName::try_from("Клуб".to_owned()).unwrap(),
        user_name: NonBlankName::try_from("Владелец".to_owned()).unwrap(),
        login: "owner@example.com".to_owned(),
        password: "password123".to_owned(),
        timezone: timezone.to_owned(),
        currency: Currency::Rub,
    };
    let user = sign_up(
        &mut tx,
        &request,
        Lang::Ru,
        None,
        Timestamp::now(),
        "https://crm.test",
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    user.org_id
}

/// Пробы, в которых Rust сознательно расходится с Kotlin, с ожидаемым значением Rust вместо значения Kotlin:
/// аудит пишет регистрация (Kotlin-фикстура регистрирует без декоратора `AuditAuth`), сохранение кастомных
/// полей и переходы занятий (агрегат Rust пишет аудит сам, Kotlin-наполнение обходит декораторы).
fn rust_audit(kotlin: &str, sessions: &str) -> String {
    let completed = sessions
        .split(',')
        .filter_map(|it| it.split_once('='))
        .filter(|(status, _)| *status == "cancelled" || *status == "completed")
        .map(|(_, n)| n.parse::<i64>().unwrap())
        .sum::<i64>();
    let mut entries: Vec<String> = kotlin.split(',').map(str::to_owned).collect();
    entries.push("-/auth_signup=1".to_owned());
    entries.push("custom_field/create=3".to_owned());
    entries.push(format!("session/update={completed}"));
    entries.sort();
    entries.join(",")
}

/// Отбор аудита без записей, которых в Kotlin-наполнении нет (см. [`rust_audit`]).
const RUST_ONLY_AUDIT: &str =
    "WHERE org_id = $1 AND entity_type IS DISTINCT FROM 'session' AND action_type <> 'auth_signup'";

#[tokio::test]
async fn small_profile_with_seed_equals_kotlin_fill() {
    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    let org_id = signed_up(&db, fixture["timezone"].as_str().unwrap()).await;
    let today: Date = fixture["today"].as_str().unwrap().parse().unwrap();
    let mut tx = db.pool.begin().await.unwrap();
    let ctx = owner_ctx(&mut tx, org_id, Lang::Ru).await.unwrap();
    let mut random = DemoRandom::new(fixture["seed"].as_i64().unwrap());
    let summary = fill(
        &ctx,
        &mut tx,
        &SystemClock,
        DemoProfile::Small,
        &mut random,
        today,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    let expected = &fixture["summary"];
    assert_eq!(
        [
            summary.clients,
            summary.groups,
            summary.sessions,
            summary.sales
        ],
        ["clients", "groups", "sessions", "sales"].map(|it| expected[it].as_i64().unwrap())
    );
    let probes = fixture["probes"].as_array().unwrap();
    let kotlin = |name: &str| {
        probes.iter().find(|it| it["name"] == name).unwrap()["value"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let mut mismatches = Vec::new();
    for probe in probes {
        let name = probe["name"].as_str().unwrap();
        let mut sql = probe["sql"].as_str().unwrap().replace(":org", "$1");
        if name == "auditDays" {
            sql = sql.replace("WHERE org_id = $1", RUST_ONLY_AUDIT);
        }
        let actual: Option<String> = sqlx::query_scalar(&sql)
            .bind(org_id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        let expected = match name {
            "audit" => Some(rust_audit(&kotlin("audit"), &kotlin("sessionsByStatus"))),
            _ => probe["value"].as_str().map(str::to_owned),
        };
        if actual != expected {
            mismatches.push(format!(
                "{name}:\n  rust   {actual:?}\n  kotlin {expected:?}"
            ));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));

    let mut tx = db.pool.begin().await.unwrap();
    let error = fill(
        &ctx,
        &mut tx,
        &SystemClock,
        DemoProfile::Small,
        &mut random,
        today,
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "DEMO_ORG_NOT_EMPTY");
}
