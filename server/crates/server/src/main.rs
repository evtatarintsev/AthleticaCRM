//! Корень сборки Rust-сервера: CLI `athletica` (`server::cli`). `serve` применяет миграции, запускает воркеры и
//! поднимает публичный HTTP-сервер и закрытый listener платформы.

use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::Context;
use athletica_core::schema::MIGRATOR;
use server::cli::Command;
use server::config::Config;
use server::state::AppState;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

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
    }
}

/// Сервер на порту `PORT`; в отладочной сборке — режим разработки (слабый `JWT_SECRET` допустим).
/// Перед стартом применяет миграции `server/migrations` и запускает фоновые воркеры; периодические задачи — без
/// тестовых хуков (со стендовыми хуками их запускает `jobs/run`).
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
    tracing::info!("Применяются миграции базы данных");
    MIGRATOR.run(&db).await.context("миграции базы данных")?;
    tracing::info!("Миграции базы данных применены");
    let state = AppState::new(&config, db)?;
    let _workers = state.workers.start(!config.test_hooks_enabled());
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
    let admin = if config.admin_socket.is_empty() {
        None
    } else {
        let origin = url::Url::parse(&config.admin_origin).context("некорректный ADMIN_ORIGIN")?;
        anyhow::ensure!(
            origin.scheme() == "https"
                && origin.origin().ascii_serialization() == config.admin_origin,
            "ADMIN_ORIGIN должен содержать HTTPS origin без пути"
        );
        let listener = server::platform_admin::listener(Path::new(&config.admin_socket)).await?;
        let router = server::platform_admin::app(
            state.db.clone(),
            state.clock.clone(),
            config.admin_origin.parse()?,
            config.jwt_secret.into_bytes(),
        );
        Some((listener, router))
    };
    let app = server::app(Arc::new(state));
    let listener =
        tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], config.port))).await?;
    tracing::info!("Слушаю порт {}", config.port);
    let public = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    );
    if let Some((listener, router)) = admin {
        tokio::try_join!(async { public.await }, async {
            axum::serve(listener, router).await
        })?;
    } else {
        public.await?;
    }
    Ok(())
}
