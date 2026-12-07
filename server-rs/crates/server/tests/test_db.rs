//! Фикстура тестовой базы (design.md, D9): база на тест из шаблона, собранного миграциями `server-rs/migrations`.
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use athletica_core::schema::MIGRATOR;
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

/// Повторный запуск миграций на мигрированной базе ничего не делает — так `serve` стартует второй раз.
#[tokio::test]
async fn migrations_are_recorded_and_rerun_is_noop() {
    let db = TestDb::new().await.unwrap();
    MIGRATOR.run(&db.pool).await.unwrap();
    let versions: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(&db.pool)
            .await
            .unwrap();
    assert_eq!(
        versions,
        MIGRATOR.iter().map(|m| m.version).collect::<Vec<_>>()
    );
}
