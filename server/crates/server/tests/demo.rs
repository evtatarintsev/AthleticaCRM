//! Демо-наполнение на эталоне Kotlin (`fixtures/kotlin_demo.json`, эталон заморожен):
//! то же зерно, профиль и дата дают ту же организацию — справочники, клиенты, расписание, журналы, абонементы,
//! продажи, оплаты, задачи и события сравниваются пробами SQL Kotlin с учётом ожидаемых различий.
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
use jiff_sqlx::ToSqlx;
use serde_json::Value;
use server::demo::timestamps::{CHILD_COLUMNS, ORG_COLUMNS};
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
        &SystemClock,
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
    entries.push("business_process/update=1".to_owned());
    entries.push("custom_field/create=3".to_owned());
    entries.push(format!("session/update={completed}"));
    entries.sort();
    entries.join(",")
}

/// Отбор аудита без записей, которых в Kotlin-наполнении нет (см. [`rust_audit`]).
const RUST_ONLY_AUDIT: &str = "WHERE org_id = $1 AND entity_type IS DISTINCT FROM 'session'
    AND entity_type IS DISTINCT FROM 'business_process' AND action_type <> 'auth_signup'";

#[tokio::test]
async fn small_profile_with_seed_equals_kotlin_fill() {
    const UNLIMITED_MEMBERSHIP: &str = "Безлимит на месяц";

    let fixture = fixture();
    let db = TestDb::new().await.unwrap();
    let org_id = signed_up(&db, fixture["timezone"].as_str().unwrap()).await;
    let today: Date = fixture["today"].as_str().unwrap().parse().unwrap();
    let started_at = Timestamp::now();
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
    let unlimited_modes: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT close_mode FROM memberships WHERE org_id = $1 AND name = $2",
    )
    .bind(org_id)
    .bind(UNLIMITED_MEMBERSHIP)
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(unlimited_modes, ["MANUAL"]);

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
        match name {
            "auditDays" => sql = sql.replace("WHERE org_id = $1", RUST_ONLY_AUDIT),
            // Сохраняем контрольную сумму Kotlin после отдельной проверки нового режима.
            "memberships" => {
                assert!(sql.contains("m.close_mode"));
                sql = sql.replace(
                    "m.close_mode",
                    "CASE WHEN m.name = $2 AND m.close_mode = 'MANUAL' THEN 'ON_EXPIRY' ELSE m.close_mode END",
                );
            }
            _ => {}
        }
        let mut query = sqlx::query_scalar(&sql).bind(org_id);
        if name == "memberships" {
            query = query.bind(UNLIMITED_MEMBERSHIP);
        }
        let actual: Option<String> = query.fetch_one(&db.pool).await.unwrap();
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
    assert_eq!(
        late_columns(&db, org_id, started_at).await,
        Vec::<String>::new()
    );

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

/// Сдвигаемые колонки, в которых у организации [org_id] остались строки не раньше момента [at] начала наполнения
/// (`lateColumns` Kotlin `DemoDataTest`): технические времена должны лечь в дни истории.
async fn late_columns(db: &TestDb, org_id: OrgId, at: Timestamp) -> Vec<String> {
    let own = ORG_COLUMNS.iter().map(|(table, column)| {
        (
            format!("{table}.{column}"),
            format!("SELECT count(*) FROM {table} WHERE org_id = $1 AND {column} >= $2"),
        )
    });
    let child = CHILD_COLUMNS
        .iter()
        .map(|(table, column, parent, reference)| {
            (
                format!("{table}.{column}"),
                format!(
                    "SELECT count(*) FROM {table} c JOIN {parent} p ON p.id = c.{reference} \
                     WHERE p.org_id = $1 AND c.{column} >= $2"
                ),
            )
        });
    let mut late = Vec::new();
    for (name, sql) in own.chain(child) {
        let n: i64 = sqlx::query_scalar(&sql)
            .bind(org_id)
            .bind(at.to_sqlx())
            .fetch_one(&db.pool)
            .await
            .unwrap();
        if n > 0 {
            late.push(format!("{name}={n}"));
        }
    }
    late
}
