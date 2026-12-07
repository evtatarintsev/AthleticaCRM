//! Корень сборки Rust-сервера: `athletica serve` поднимает HTTP-сервер над базой, которую мигрирует
//! Kotlin/Liquibase — миграции здесь не запускаются (design.md, D12). Остальные команды CLI — задача 14.2.

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use server::config::Config;
use server::state::AppState;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    match std::env::args().nth(1).as_deref() {
        Some("serve") => serve().await,
        _ => {
            eprintln!("Использование: athletica serve");
            std::process::exit(2);
        }
    }
}

/// Сервер на порту `PORT`; в отладочной сборке — режим разработки (слабый `JWT_SECRET` допустим).
/// Фоновые воркеры (`state.workers.start`) не запускаются до задачи 14.4: очереди пока обрабатывает Kotlin.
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
    let state = AppState::new(&config, db)?;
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
