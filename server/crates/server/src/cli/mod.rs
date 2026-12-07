//! CLI `athletica` — аналог `admin/` Kotlin (clikt): режим `serve` и команды `admin` (спека `admin-cli`,
//! design.md, D15, `docs/cli.md`).
//!
//! Команды `admin` поднимают только пул базы из `POSTGRES_URL`, `POSTGRES_USER`, `POSTGRES_PASSWORD` — без
//! HTTP-порта, миграций, хранилища и воркеров. Справка и ошибки разбора аргументов базу не открывают и
//! переменных окружения не требуют. Результаты — в stdout, ошибки — в stderr с кодом возврата 1, как у clikt.

mod org;

use std::io::{BufRead, IsTerminal};
use std::process::ExitCode;

use anyhow::Context;
use athletica_core::errors::AppError;
use athletica_core::ids::OrgId;
use clap::error::ErrorKind;
use clap::{Parser, Subcommand};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

pub use org::OrgCommand;

/// AthleticaCRM: веб-сервер и административные команды.
#[derive(Debug, Parser)]
#[command(name = "athletica", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Режим работы приложения.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Запустить веб-сервер.
    Serve,
    /// Административные операции над данными.
    #[command(subcommand)]
    Admin(AdminCommand),
}

/// Административные операции над данными.
#[derive(Debug, Subcommand)]
pub enum AdminCommand {
    /// Операции над организациями.
    #[command(subcommand)]
    Org(OrgCommand),
    /// Операции над пользователями.
    #[command(subcommand)]
    User(UserCommand),
    /// Операции над доменными событиями.
    #[command(subcommand)]
    Events(EventsCommand),
}

/// Операции над пользователями; пользователь не принадлежит одной организации.
#[derive(Debug, Subcommand)]
pub enum UserCommand {
    /// Сбросить пароль пользователя.
    ResetPassword {
        /// Логин пользователя (точное совпадение).
        #[arg(value_name = "login")]
        login: String,
    },
}

/// Операции над доменными событиями.
#[derive(Debug, Subcommand)]
pub enum EventsCommand {
    /// Перезапустить неуспешные доменные события.
    RetryFailed {
        /// Только события организации.
        #[arg(long = "org", value_parser = uuid_option)]
        org: Option<Uuid>,
        /// Только одно событие.
        #[arg(long = "event", value_parser = uuid_option)]
        event: Option<Uuid>,
    },
}

/// Команда из аргументов процесса. Справка, в том числе при вызове группы без подкоманды, печатается в stdout
/// с кодом 0; ошибка разбора — в stderr с кодом 1, как у clikt (clap по умолчанию выходит с 2 и справку без
/// подкоманды пишет в stderr).
pub fn parse() -> Result<Command, ExitCode> {
    Cli::try_parse().map(|cli| cli.command).map_err(|err| {
        if err.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
            print!("{}", err.render());
            return ExitCode::SUCCESS;
        }
        let _ = err.print();
        if err.use_stderr() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    })
}

/// Выполняет административную команду [command]; ошибка — в stderr и код 1.
pub async fn run_admin(command: AdminCommand) -> ExitCode {
    match admin(command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

/// Подключается к базе и выполняет [command].
async fn admin(command: AdminCommand) -> anyhow::Result<()> {
    let db = connect().await?;
    match command {
        AdminCommand::Org(command) => org::run(&db, command).await,
        AdminCommand::User(UserCommand::ResetPassword { login }) => {
            reset_password(&db, &login).await
        }
        AdminCommand::Events(EventsCommand::RetryFailed { org, event }) => {
            let mut conn = db.acquire().await?;
            let count =
                domain::events::outbox::retry_failed(&mut conn, org.map(OrgId::from), event)
                    .await?;
            println!("Возвращено в обработку событий: {count}");
            Ok(())
        }
    }
}

/// Пул базы из `POSTGRES_URL`, `POSTGRES_USER`, `POSTGRES_PASSWORD` (`AdminDi.fromEnv`); у переменных нет
/// значений по умолчанию, в отличие от `serve`.
async fn connect() -> anyhow::Result<PgPool> {
    let options = crate::config::database_options(
        &env("POSTGRES_URL")?,
        &env("POSTGRES_USER")?,
        &env("POSTGRES_PASSWORD")?,
    )?;
    PgPoolOptions::new()
        .max_connections(2)
        .connect_with(options)
        .await
        .context("нет соединения с базой POSTGRES_URL")
}

/// Значение переменной окружения [name]; не задана — ошибка с её именем.
fn env(name: &str) -> anyhow::Result<String> {
    std::env::var(name).map_err(|_| anyhow::anyhow!("Переменная окружения {name} не задана"))
}

/// UUID опции в форматах Kotlin `Uuid.parse`; иначе — ошибка разбора аргументов.
fn uuid_option(value: &str) -> Result<Uuid, String> {
    athletica_core::ids::parse_uuid(value)
        .ok_or_else(|| format!("ожидается UUID, получено \"{value}\""))
}

/// Ошибка агрегата для вывода команды: «Ошибка: <сообщение>», как `CliktError` Kotlin.
fn app_error(err: AppError) -> anyhow::Error {
    match err {
        AppError::Domain { message, .. } => anyhow::anyhow!("Ошибка: {message}"),
        other => anyhow::anyhow!("Ошибка: {other}"),
    }
}

/// Задаёт пользователю с логином [login] новый пароль без проверки старого (`ResetPasswordCommand`,
/// `UserPasswords`). Пароль запрашивается скрыто и дважды; аргумента или опции для него нет, чтобы он не попал
/// в историю shell и в список процессов. Действующие сессии не завершаются, как в Kotlin.
async fn reset_password(db: &PgPool, login: &str) -> anyhow::Result<()> {
    let not_found = || anyhow::anyhow!("Пользователь с логином \"{login}\" не найден");
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE login = $1)")
        .bind(login)
        .fetch_one(db)
        .await?;
    if !exists {
        return Err(not_found());
    }
    let password = read_password("Новый пароль")?;
    if password.is_empty() {
        anyhow::bail!("Пароль не может быть пустым");
    }
    if read_password("Повторите пароль")? != password {
        anyhow::bail!("Пароли не совпадают");
    }
    let hash = domain::passwords::password_hash(&password)?;
    let updated = sqlx::query("UPDATE users SET password_hash = $1 WHERE login = $2")
        .bind(hash)
        .bind(login)
        .execute(db)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(not_found());
    }
    println!("Пароль пользователя {login} изменён");
    Ok(())
}

/// Пароль с подсказкой [prompt]: с терминала — скрытым вводом; без терминала (`exec -T`, перенаправленный
/// stdin) — строкой из stdin с подсказкой в stderr, как mordant у Kotlin. Конец ввода — ошибка.
fn read_password(prompt: &str) -> anyhow::Result<String> {
    let interrupted = || anyhow::anyhow!("Ввод пароля прерван");
    if std::io::stdin().is_terminal() {
        return rpassword::prompt_password(format!("{prompt}: ")).map_err(|_| interrupted());
    }
    eprint!("{prompt}: ");
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line)? == 0 {
        return Err(interrupted());
    }
    let line = line.strip_suffix('\n').unwrap_or(&line);
    Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
}
