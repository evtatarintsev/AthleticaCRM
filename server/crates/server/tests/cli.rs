//! CLI `athletica` по сценариям спеки `admin-cli` и `AthleticaCliTest` Kotlin: бинарник запускается отдельным
//! процессом над базой теста — справка, ошибки разбора, коды возврата, разделение stdout и stderr, команды `admin`.
#![allow(
    clippy::unwrap_used,
    reason = "тестовый крейт: вспомогательные функции вне #[test]"
)]

use std::io::Write;
use std::process::{Command, Stdio};

use athletica_core::clock::SystemClock;
use athletica_core::ids::OrgId;
use athletica_core::lang::Lang;
use athletica_core::money::{Currency, Money};
use athletica_core::testing::TestDb;
use athletica_core::values::NonBlankName;
use domain::auth::sign_up::{SignUp, sign_up};
use domain::passwords::{password_hash, password_matches};
use jiff::Timestamp;
use uuid::Uuid;

/// Итог запуска: код возврата и потоки вывода.
struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Запускает `athletica` с аргументами [args] и вводом [stdin]; с [db] — над её базой через `POSTGRES_*`,
/// без неё — без переменных подключения (их могут задавать `mise.local.toml` и окружение разработчика).
fn athletica(db: Option<&TestDb>, args: &[&str], stdin: &str) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_athletica"));
    command
        .args(args)
        .env_remove("POSTGRES_URL")
        .env_remove("POSTGRES_USER")
        .env_remove("POSTGRES_PASSWORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(db) = db {
        let mut url = url::Url::parse(&std::env::var("TEST_DATABASE_URL").unwrap()).unwrap();
        let user = url.username().to_owned();
        let password = url.password().unwrap_or_default().to_owned();
        url.set_username("").unwrap();
        url.set_password(None).unwrap();
        url.set_path(db.name());
        command
            .env("POSTGRES_URL", format!("jdbc:{url}"))
            .env("POSTGRES_USER", user)
            .env("POSTGRES_PASSWORD", password);
    }
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    Run {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// Организация [name] в рублях с владельцем-пользователем [login].
async fn insert_org(db: &TestDb, name: &str, login: &str) -> OrgId {
    let org_id = OrgId::generate();
    let user_id = Uuid::now_v7();
    sqlx::query("INSERT INTO organizations (id, name) VALUES ($1, $2)")
        .bind(org_id)
        .bind(name)
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, 'hash')")
        .bind(user_id)
        .bind(login)
        .execute(&db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO employees (id, user_id, org_id, name, is_owner) VALUES ($1, $2, $3, 'Владелец', true)",
    )
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(org_id)
    .execute(&db.pool)
    .await
    .unwrap();
    org_id
}

/// Число строк [sql] с параметром [org_id].
async fn count(db: &TestDb, sql: &str, org_id: OrgId) -> i64 {
    sqlx::query_scalar(sql)
        .bind(org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

fn rub(minor: i64) -> String {
    Money::new(minor, Currency::Rub).formatted()
}

#[test]
fn help_works_without_database_env() {
    let run = athletica(None, &["--help"], "");
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("serve") && run.stdout.contains("admin"));
    for (args, commands) in [
        (&["admin", "--help"][..], &["org", "user", "events"][..]),
        (
            &["admin", "org", "--help"],
            &["find", "credit", "debit", "seed"],
        ),
        (&["admin", "user", "--help"], &["reset-password"]),
        (&["admin", "events", "--help"], &["retry-failed"]),
    ] {
        let run = athletica(None, args, "");
        assert_eq!(run.code, 0, "{args:?}");
        commands
            .iter()
            .for_each(|it| assert!(run.stdout.contains(it), "{args:?}: {it}"));
    }
}

/// Без подкоманды — справка уровня в stdout и код 0, как у clikt; подкоманды `help` у clikt нет.
#[test]
fn no_subcommand_prints_help() {
    for (args, commands) in [
        (&[][..], &["serve", "admin"][..]),
        (&["admin"], &["org", "user", "events"]),
        (&["admin", "org"], &["find", "credit", "debit", "seed"]),
    ] {
        let run = athletica(None, args, "");
        assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
        assert_eq!(run.stderr, "", "{args:?}");
        commands
            .iter()
            .for_each(|it| assert!(run.stdout.contains(it), "{args:?}: {it}"));
        assert!(!run.stdout.contains("Print this message"), "{args:?}");
    }
    let help = athletica(None, &["help"], "");
    assert_eq!(help.code, 1);
    assert!(help.stderr.contains("unrecognized subcommand"));
}

#[test]
fn unknown_subcommand_fails_to_stderr() {
    let run = athletica(None, &["админ"], "");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, "");
    assert!(
        run.stderr.contains("unrecognized subcommand"),
        "{}",
        run.stderr
    );
}

#[test]
fn parse_errors_fail_before_database() {
    for (args, expected) in [
        (
            &["admin", "org", "credit", "Атлет", "1000"][..],
            "--description",
        ),
        (&["admin", "org", "debit", "Атлет", "1000"], "--description"),
        (
            &[
                "admin",
                "user",
                "reset-password",
                "trainer@example.com",
                "пароль",
            ],
            "unexpected argument",
        ),
        (&["admin", "org", "seed", "Клуб", "--size=huge"], "--size"),
        (
            &["admin", "events", "retry-failed", "--org", "zz"],
            "ожидается UUID",
        ),
    ] {
        let run = athletica(None, args, "");
        assert_eq!(run.code, 1, "{args:?}");
        assert_eq!(run.stdout, "", "{args:?}");
        assert!(run.stderr.contains(expected), "{args:?}: {}", run.stderr);
        assert!(!run.stderr.contains("POSTGRES_URL"), "{args:?}");
    }
}

#[test]
fn admin_command_without_database_env_names_variable() {
    let run = athletica(None, &["admin", "org", "find", "Клуб"], "");
    assert_eq!(run.code, 1);
    assert_eq!(run.stdout, "");
    assert!(
        run.stderr
            .contains("Переменная окружения POSTGRES_URL не задана")
    );
}

#[tokio::test]
async fn find_prints_each_query_separately() {
    let db = TestDb::new().await.unwrap();
    let org_id = insert_org(&db, "Клуб Атлет", "owner@example.com").await;

    let run = athletica(
        Some(&db),
        &["admin", "org", "find", "нетсовпадений", "атлет"],
        "",
    );

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        format!(
            "Не найдено: нетсовпадений\nРезультаты для \"атлет\":\n  {org_id}  Клуб Атлет  (владелец: owner@example.com, валюта: RUB)\n"
        )
    );
    let by_login = athletica(Some(&db), &["admin", "org", "find", "OWNER@"], "");
    assert!(by_login.stdout.contains(&org_id.to_string()));
}

#[tokio::test]
async fn credit_and_debit_change_balance() {
    let db = TestDb::new().await.unwrap();
    let org_id = insert_org(&db, "Клуб Атлет", "owner@example.com").await;

    let credit = athletica(
        Some(&db),
        &[
            "admin",
            "org",
            "credit",
            "Атлет",
            "1000",
            "--description=Пополнение",
        ],
        "",
    );
    assert_eq!(credit.code, 0, "{}", credit.stderr);
    assert_eq!(
        credit.stdout,
        format!(
            "Организация: Клуб Атлет ({org_id})\nКорректировка: +{}\nНовый баланс:  {}\n",
            rub(100_000),
            rub(100_000)
        )
    );

    let debit = athletica(
        Some(&db),
        &[
            "admin",
            "org",
            "debit",
            &org_id.to_string(),
            "250.50",
            "--description",
            "Списание",
        ],
        "",
    );
    assert_eq!(debit.code, 0, "{}", debit.stderr);
    assert!(
        debit
            .stdout
            .contains(&format!("Корректировка: {}", rub(-25_050)))
    );
    assert!(
        debit
            .stdout
            .contains(&format!("Новый баланс:  {}", rub(74_950)))
    );
    let kinds: Vec<String> = sqlx::query_scalar(
        "SELECT operation_type::text FROM org_balance_journal WHERE org_id = $1 ORDER BY created_at, id",
    )
    .bind(org_id)
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(kinds, ["admin_credit", "admin_debit"]);

    let zero = athletica(
        Some(&db),
        &["admin", "org", "credit", "Атлет", "0", "--description=Ноль"],
        "",
    );
    assert_eq!(zero.code, 1);
    assert!(
        zero.stderr
            .contains("Ошибка: Сумма корректировки не может быть нулевой")
    );
}

#[tokio::test]
async fn ambiguous_and_missing_org_are_rejected() {
    let db = TestDb::new().await.unwrap();
    let first = insert_org(&db, "Клуб Атлет", "one@example.com").await;
    let second = insert_org(&db, "Клуб Атлетика", "two@example.com").await;

    let ambiguous = athletica(
        Some(&db),
        &[
            "admin",
            "org",
            "credit",
            "Клуб",
            "10",
            "--description=Пополнение",
        ],
        "",
    );
    assert_eq!(ambiguous.code, 1);
    assert_eq!(ambiguous.stdout, "");
    assert!(ambiguous.stderr.contains(&first.to_string()));
    assert!(ambiguous.stderr.contains(&second.to_string()));

    let missing = athletica(
        Some(&db),
        &[
            "admin",
            "org",
            "credit",
            "нетсовпадений",
            "10",
            "--description=Пополнение",
        ],
        "",
    );
    assert_eq!(missing.code, 1);
    assert_eq!(missing.stdout, "");
    assert!(
        missing
            .stderr
            .contains("Организация не найдена: нетсовпадений")
    );
    let journal = count(
        &db,
        "SELECT count(*) FROM org_balance_journal WHERE org_id = $1",
        first,
    )
    .await;
    assert_eq!(journal, 0);
}

/// Пользователь [login] с паролем [password].
async fn insert_user(db: &TestDb, login: &str, password: &str) {
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(login)
        .bind(password_hash(password).unwrap())
        .execute(&db.pool)
        .await
        .unwrap();
}

/// Хеш пароля пользователя [login].
async fn stored_hash(db: &TestDb, login: &str) -> String {
    sqlx::query_scalar("SELECT password_hash FROM users WHERE login = $1")
        .bind(login)
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn reset_password_replaces_password_without_echoing_it() {
    let db = TestDb::new().await.unwrap();
    insert_user(&db, "trainer@example.com", "старый-пароль").await;
    let args = ["admin", "user", "reset-password", "trainer@example.com"];

    let run = athletica(Some(&db), &args, "новый-пароль\nновый-пароль\n");

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "Пароль пользователя trainer@example.com изменён\n"
    );
    assert!(!run.stderr.contains("новый-пароль"));
    let hash = stored_hash(&db, "trainer@example.com").await;
    assert!(password_matches("новый-пароль", &hash));
    assert!(!password_matches("старый-пароль", &hash));
}

#[tokio::test]
async fn reset_password_rejects_unknown_user_empty_mismatch_and_eof() {
    let db = TestDb::new().await.unwrap();
    insert_user(&db, "trainer@example.com", "старый-пароль").await;
    let unknown = athletica(
        Some(&db),
        &["admin", "user", "reset-password", "nobody@example.com"],
        "новый-пароль\nновый-пароль\n",
    );
    assert_eq!(unknown.code, 1);
    assert_eq!(unknown.stdout, "");
    assert!(
        unknown
            .stderr
            .contains("Пользователь с логином \"nobody@example.com\" не найден")
    );
    for (stdin, expected) in [
        ("\n\n", "Пароль не может быть пустым"),
        ("новый-пароль\nдругой-пароль\n", "Пароли не совпадают"),
        ("новый-пароль\n", "Ввод пароля прерван"),
    ] {
        let run = athletica(
            Some(&db),
            &["admin", "user", "reset-password", "trainer@example.com"],
            stdin,
        );
        assert_eq!(run.code, 1, "{expected}");
        assert_eq!(run.stdout, "", "{expected}");
        assert!(run.stderr.contains(expected), "{}", run.stderr);
    }
    assert!(password_matches(
        "старый-пароль",
        &stored_hash(&db, "trainer@example.com").await
    ));
}

/// Регистрирует организацию [name] — пустую, как после регистрации.
async fn signed_up(db: &TestDb, name: &str) -> OrgId {
    let mut tx = db.pool.begin().await.unwrap();
    let request = SignUp {
        company_name: NonBlankName::try_from(name.to_owned()).unwrap(),
        user_name: NonBlankName::try_from("Владелец".to_owned()).unwrap(),
        login: "owner@example.com".to_owned(),
        password: "password123".to_owned(),
        timezone: "Europe/Moscow".to_owned(),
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

#[tokio::test]
async fn seed_fills_empty_org_without_credentials() {
    let db = TestDb::new().await.unwrap();
    let org_id = signed_up(&db, "Клуб Демо").await;
    // У организации, созданной до появления процессов, справочники уже есть.
    let mut tx = db.pool.begin().await.unwrap();
    for table in [
        "business_process_bindings",
        "business_process_versions",
        "business_processes",
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE org_id = $1"))
            .bind(org_id)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    tx.commit().await.unwrap();

    let run = athletica(
        Some(&db),
        &["admin", "org", "seed", &org_id.to_string()],
        "",
    );

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.starts_with(&format!(
        "Организация: Клуб Демо ({org_id})\nКлиентов: 60, групп: 6, занятий: "
    )));
    assert!(
        run.stdout
            .ends_with("\nСписания по посещениям применит воркер событий запущенного сервера.\n")
    );
    assert!(!run.stdout.contains("owner@example.com"));
    assert!(!run.stdout.to_lowercase().contains("парол") && !run.stdout.contains("password"));
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM clients WHERE org_id = $1",
            org_id
        )
        .await,
        60
    );
    let accounts = "SELECT count(*) FROM employees WHERE org_id = $1 AND user_id IS NOT NULL";
    assert_eq!(count(&db, accounts, org_id).await, 1);
    let active_processes = "SELECT count(*) FROM business_process_bindings
                            WHERE org_id = $1 AND active_version_id IS NOT NULL";
    assert_eq!(count(&db, active_processes, org_id).await, 1);
}

#[tokio::test]
async fn seed_rejects_non_empty_org() {
    let db = TestDb::new().await.unwrap();
    let org_id = signed_up(&db, "Клуб Занят").await;
    sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Клиент', 'MALE')")
        .bind(Uuid::now_v7())
        .bind(org_id)
        .execute(&db.pool)
        .await
        .unwrap();

    let run = athletica(
        Some(&db),
        &[
            "admin",
            "org",
            "seed",
            "Клуб Занят",
            "--size=medium",
            "--seed=42",
        ],
        "",
    );

    assert_eq!(run.code, 1);
    assert!(
        run.stderr
            .contains("наполнить можно только новую организацию"),
        "{}",
        run.stderr
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM clients WHERE org_id = $1",
            org_id
        )
        .await,
        1
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM groups WHERE org_id = $1", org_id).await,
        0
    );
}

/// Неуспешное событие организации [org_id].
async fn failed_event(db: &TestDb, org_id: OrgId) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO domain_events (id, org_id, event_type, payload, retry_count, failed_at)
         VALUES ($1, $2, 'X', '{\"type\":\"X\"}', 12, now())",
    )
    .bind(id)
    .bind(org_id)
    .execute(&db.pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn events_retry_failed_respects_filters() {
    let db = TestDb::new().await.unwrap();
    let first = insert_org(&db, "Первый", "one@example.com").await;
    let second = insert_org(&db, "Второй", "two@example.com").await;
    let event = failed_event(&db, first).await;
    failed_event(&db, first).await;
    failed_event(&db, second).await;

    let one = athletica(
        Some(&db),
        &[
            "admin",
            "events",
            "retry-failed",
            "--org",
            &first.to_string(),
            "--event",
            &event.to_string(),
        ],
        "",
    );
    assert_eq!(one.code, 0, "{}", one.stderr);
    assert_eq!(one.stdout, "Возвращено в обработку событий: 1\n");
    let org = athletica(
        Some(&db),
        &[
            "admin",
            "events",
            "retry-failed",
            "--org",
            &first.to_string(),
        ],
        "",
    );
    assert_eq!(org.stdout, "Возвращено в обработку событий: 1\n");
    let all = athletica(Some(&db), &["admin", "events", "retry-failed"], "");
    assert_eq!(all.stdout, "Возвращено в обработку событий: 1\n");
    let failed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM domain_events WHERE failed_at IS NOT NULL OR retry_count <> 0",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(failed, 0);
}
