//! Фикстура тестовой базы (design.md, D9): база на тест из шаблона Liquibase-файлов.
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use athletica_core::testing::{TestDb, admin_options};

#[tokio::test]
async fn each_test_gets_its_own_database_with_schema() {
    let (first, second) = tokio::join!(TestDb::new(), TestDb::new());
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_ne!(first.name(), second.name());

    sqlx::query("INSERT INTO organizations (id, name) VALUES (gen_random_uuid(), 'Школа')")
        .execute(&first.pool)
        .await
        .unwrap();
    assert_eq!(organizations(&first).await, 1);
    assert_eq!(organizations(&second).await, 0);
}

async fn organizations(db: &TestDb) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM organizations")
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn database_is_dropped_with_fixture() {
    let db = TestDb::new().await.unwrap();
    let name = db.name().to_owned();
    drop(db);
    let admin = sqlx::PgPool::connect_with(admin_options().unwrap())
        .await
        .unwrap();
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(&name)
            .fetch_one(&admin)
            .await
            .unwrap();
    assert!(!exists, "{name}");
}

/// Схема шаблона совпадает со схемой, которую строит Liquibase (без его служебных таблиц).
///
/// Запуск: базу `LIQUIBASE_DATABASE_URL` мигрирует Kotlin (`athletica serve`), дамп снимает `pg_dump` из
/// `PG_DUMP` (команда; по умолчанию `pg_dump`, версия не ниже сервера) — см. `server-rs/README.md`.
#[tokio::test]
#[ignore = "нужна база после Liquibase: LIQUIBASE_DATABASE_URL"]
async fn template_schema_matches_liquibase() {
    let liquibase = std::env::var("LIQUIBASE_DATABASE_URL").unwrap();
    let db = TestDb::new().await.unwrap();
    let server = std::env::var("TEST_DATABASE_URL").unwrap();
    let (server, _) = server.rsplit_once('/').unwrap();
    let template_schema = schema(&format!("{server}/{}", db.name()));
    let liquibase_schema = schema(&liquibase);
    assert!(
        template_schema == liquibase_schema,
        "схемы различаются:\n{}",
        diff(&template_schema, &liquibase_schema)
    );
}

/// Дамп схемы базы [url] без служебных таблиц Liquibase, строк-комментариев и случайного ключа `\restrict`.
fn schema(url: &str) -> Vec<String> {
    let command = std::env::var("PG_DUMP").unwrap_or_else(|_| "pg_dump".into());
    let mut parts = command.split_whitespace();
    let output = std::process::Command::new(parts.next().unwrap())
        .args(parts)
        .args([
            "--schema-only",
            "--no-owner",
            "--no-privileges",
            "--exclude-table=databasechangelog",
            "--exclude-table=databasechangeloglock",
            url,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter(|line| {
            !line.starts_with("--")
                && !line.starts_with("\\restrict")
                && !line.starts_with("\\unrestrict")
        })
        .map(str::to_owned)
        .collect()
}

/// Строки, которые есть только в одном из дампов.
fn diff(left: &[String], right: &[String]) -> String {
    let only = |a: &[String], b: &[String], sign: &str| {
        a.iter()
            .filter(|line| !b.contains(line))
            .map(|line| format!("{sign} {line}"))
            .collect::<Vec<_>>()
    };
    [
        only(left, right, "шаблон:"),
        only(right, left, "liquibase:"),
    ]
    .concat()
    .join("\n")
}
