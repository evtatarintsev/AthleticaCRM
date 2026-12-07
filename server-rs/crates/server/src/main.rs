//! Корень сборки Rust-сервера: CLI `athletica` (`server::cli`). `serve` поднимает HTTP-сервер; пока работает Kotlin,
//! схемой владеет Liquibase, а очередями — Kotlin-воркеры (design.md, D12; решение 20): см. [`OWNS_DATABASE`].
//! Команды `admin` поднимают только пул базы (D15).

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::Context;
use athletica_core::schema::MIGRATOR;
use server::cli::Command;
use server::config::Config;
use server::state::AppState;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

/// Rust-сервер — единственный сервер базы: `serve` применяет миграции `server-rs/migrations` и запускает воркеры.
/// Включается в задаче 14.4 вместе с выключением Kotlin-сервиса: Liquibase и `sqlx migrate` на одной базе не
/// работают (у каждого свой журнал миграций), а очереди должен обрабатывать один процесс (решение 20).
const OWNS_DATABASE: bool = false;

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    match server::cli::parse() {
        Err(code) => Ok(code),
        Ok(Command::Serve) => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
                )
                .init();
            serve().await?;
            Ok(ExitCode::SUCCESS)
        }
        Ok(Command::Admin(command)) => Ok(server::cli::run_admin(command).await),
    }
}

/// Сервер на порту `PORT`; в отладочной сборке — режим разработки (слабый `JWT_SECRET` допустим).
/// Миграции и фоновые воркеры — только при [`OWNS_DATABASE`]; периодические задачи, как у Kotlin, — без тестовых
/// хуков (со стендовыми хуками их запускает `jobs/run`).
async fn serve() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    config.check_secrets(cfg!(debug_assertions))?;
    // пул как у Kotlin: от 2 до 10 соединений
    let db = PgPoolOptions::new()
        .min_connections(2)
        .max_connections(10)
        .connect_with(config.database_options()?)
        .await
        .context("нет соединения с базой POSTGRES_URL")?;
    if OWNS_DATABASE {
        tracing::info!("Применяются миграции базы данных");
        MIGRATOR.run(&db).await.context("миграции базы данных")?;
        tracing::info!("Миграции базы данных применены");
    }
    let state = AppState::new(&config, db)?;
    let _workers = OWNS_DATABASE.then(|| state.workers.start(!config.test_hooks_enabled()));
    tracing::info!(
        "Подключение к хранилищу {}, бакет {}...",
        config.storage.endpoint,
        config.storage.bucket
    );
    state
        .storage
        .ensure_bucket()
        .await
        .context("хранилище STORAGE_ENDPOINT недоступно")?;
    tracing::info!("Хранилище доступно");
    let app = server::app(Arc::new(state));
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], config.port))).await?;
    tracing::info!("Слушаю порт {}", config.port);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
