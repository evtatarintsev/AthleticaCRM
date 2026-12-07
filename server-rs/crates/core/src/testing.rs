//! Опоры тестов других крейтов (фича `test-support`, design.md, D9): своя база на тест из базы-шаблона
//! и конструктор контекста сотрудника — аналог `employeeContext()`.
//!
//! Шаблон `athletica_tpl_<хеш>` наполняется файлами Liquibase `server/.../db/changelog/changes/*.sql` в порядке
//! `includeAll` (по имени), каждый файл — одним `raw_sql`: директивы Liquibase — SQL-комментарии. Шаблон
//! создаётся один раз на набор файлов под advisory lock (nextest запускает каждый тест отдельным процессом),
//! каждый тест получает свою базу `CREATE DATABASE … TEMPLATE` и удаляет её в конце.
//! Postgres — по `TEST_DATABASE_URL` (пользователь с правом `CREATEDB`).

pub mod clientapp;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::str::FromStr;

use anyhow::Context;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, PgConnection, PgPool};
use uuid::Uuid;

use crate::auth::{BranchAccess, EmployeeActor, EmployeeCtx, EmployeePermissions};
use crate::ids::{BranchId, EmployeeId, OrgId, UserId};
use crate::lang::Lang;
use crate::money::Currency;

/// Каталог файлов схемы Liquibase; после переключения (задача 14.3) — baseline-миграция.
const SCHEMA_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../server/src/main/resources/db/changelog/changes"
);

/// Ключ advisory lock сборки шаблона.
const TEMPLATE_LOCK: i64 = 0x6174_686c_5f74_706c;

/// База данных одного теста; удаляется при drop.
pub struct TestDb {
    /// Пул соединений к базе теста.
    pub pool: PgPool,
    /// Подключение к серверу Postgres из `TEST_DATABASE_URL`.
    admin: PgConnectOptions,
    /// Имя базы теста.
    name: String,
}

impl TestDb {
    /// Новая база со схемой из шаблона; шаблон создаётся, если его ещё нет.
    pub async fn new() -> anyhow::Result<Self> {
        let admin = admin_options()?;
        let template = template(&admin).await?;
        let name = format!("athletica_test_{}", Uuid::now_v7().simple());
        let mut conn = PgConnection::connect_with(&admin).await?;
        sqlx::raw_sql(&format!(
            r#"CREATE DATABASE "{name}" TEMPLATE "{template}""#
        ))
        .execute(&mut conn)
        .await?;
        conn.close().await?;
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect_with(admin.clone().database(&name))
            .await?;
        Ok(Self { pool, admin, name })
    }

    /// Имя базы теста.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Контекст сотрудника новой организации — то, что нужно почти каждому DB-тесту раздела: организация и
    /// пользователь (на него ссылается журнал аудита) есть в базе, остальное — как у [`employee_ctx`].
    pub async fn ctx(&self) -> anyhow::Result<EmployeeCtx> {
        let ctx = employee_ctx(OrgId::generate());
        sqlx::query("INSERT INTO organizations (id, name) VALUES ($1, 'Организация')")
            .bind(ctx.org_id)
            .execute(&self.pool)
            .await?;
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, '')")
            .bind(ctx.user_id)
            .bind(ctx.user_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(ctx)
    }

    /// Записывает в базу сотрудника контекста [ctx] (идентификатор, имя, владелец) с логином `ctx.user_id`
    /// и доступом ко всем филиалам — для тестов, которым нужна строка `employees` автора запроса.
    pub async fn insert_employee(&self, ctx: &EmployeeCtx) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO employees (id, org_id, user_id, name, is_owner) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(ctx.employee.id)
        .bind(ctx.org_id)
        .bind(ctx.user_id)
        .bind(&ctx.employee.name)
        .bind(ctx.employee.is_owner)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let admin = self.admin.clone();
        let sql = format!(r#"DROP DATABASE IF EXISTS "{}" WITH (FORCE)"#, self.name);
        // drop синхронный и может идти внутри рантайма теста: удаление — в своём потоке со своим рантаймом
        let dropped = std::thread::spawn(move || -> anyhow::Result<()> {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async {
                    let mut conn = PgConnection::connect_with(&admin).await?;
                    sqlx::raw_sql(&sql).execute(&mut conn).await?;
                    conn.close().await?;
                    anyhow::Ok(())
                })
        })
        .join();
        if !matches!(dropped, Ok(Ok(()))) {
            eprintln!("Тестовая база {} не удалена: {dropped:?}", self.name);
        }
    }
}

/// Подключение к серверу Postgres из `TEST_DATABASE_URL`.
pub fn admin_options() -> anyhow::Result<PgConnectOptions> {
    let url = std::env::var("TEST_DATABASE_URL").context(
        "TEST_DATABASE_URL не задан: DB-тестам нужен Postgres (см. server-rs/README.md)",
    )?;
    Ok(PgConnectOptions::from_str(&url)?)
}

/// Имя базы-шаблона для текущих файлов схемы; создаёт шаблон под advisory lock, если его нет.
pub async fn template(admin: &PgConnectOptions) -> anyhow::Result<String> {
    let files = schema_files()?;
    let mut hasher = DefaultHasher::new();
    files.hash(&mut hasher);
    let name = format!("athletica_tpl_{:016x}", hasher.finish());

    let mut conn = PgConnection::connect_with(admin).await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(TEMPLATE_LOCK)
        .execute(&mut conn)
        .await?;
    let built = build_template(&mut conn, admin, &name, &files).await;
    sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(TEMPLATE_LOCK)
        .execute(&mut conn)
        .await?;
    conn.close().await?;
    built?;
    Ok(name)
}

/// Файлы схемы `(имя, содержимое)` в порядке `includeAll`.
fn schema_files() -> anyhow::Result<Vec<(String, String)>> {
    let mut files = std::fs::read_dir(Path::new(SCHEMA_DIR))
        .with_context(|| format!("нет каталога схемы {SCHEMA_DIR}"))?
        .map(|entry| {
            let path = entry?.path();
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok((name, path))
        })
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(name, _)| name.ends_with(".sql"))
        .map(|(name, path)| Ok((name, std::fs::read_to_string(path)?)))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.sort();
    Ok(files)
}

/// Создаёт шаблон [name] из [files], если его нет. Схема собирается в базе `<name>_build` и переименовывается
/// одним шагом, поэтому прерванная сборка не оставляет недостроенный шаблон.
async fn build_template(
    conn: &mut PgConnection,
    admin: &PgConnectOptions,
    name: &str,
    files: &[(String, String)],
) -> anyhow::Result<()> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(name)
            .fetch_one(&mut *conn)
            .await?;
    if exists {
        return Ok(());
    }
    let build = format!("{name}_build");
    sqlx::raw_sql(&format!(
        r#"DROP DATABASE IF EXISTS "{build}" WITH (FORCE)"#
    ))
    .execute(&mut *conn)
    .await?;
    sqlx::raw_sql(&format!(r#"CREATE DATABASE "{build}""#))
        .execute(&mut *conn)
        .await?;
    let mut schema = PgConnection::connect_with(&admin.clone().database(&build)).await?;
    for (file, sql) in files {
        sqlx::raw_sql(sql)
            .execute(&mut schema)
            .await
            .with_context(|| format!("файл схемы {file}"))?;
    }
    schema.close().await?;
    sqlx::raw_sql(&format!(r#"ALTER DATABASE "{build}" RENAME TO "{name}""#))
        .execute(&mut *conn)
        .await?;
    eprintln!("Создан шаблон тестовой базы {name}");
    Ok(())
}

/// Контекст запроса сотрудника для тестов организации [org_id] — аналог `employeeContext()`: сотрудник
/// без прав, активный, с доступом ко всем филиалам, язык русский, валюта рубль, сессионные поля — новые идентификаторы.
/// Тест меняет нужные поля через синтаксис обновления структуры.
pub fn employee_ctx(org_id: OrgId) -> EmployeeCtx {
    EmployeeCtx {
        lang: Lang::Ru,
        org_id,
        currency: Currency::Rub,
        user_id: UserId::generate(),
        branch_id: BranchId::generate(),
        username: "test@example.com".into(),
        client_ip: None,
        employee: EmployeeActor {
            id: EmployeeId::generate(),
            name: "Сотрудник".into(),
            is_owner: false,
            is_active: true,
            permissions: EmployeePermissions::default(),
            available_branches: BranchAccess::All,
        },
        session_id: None,
    }
}
