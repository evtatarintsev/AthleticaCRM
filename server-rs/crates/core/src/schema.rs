//! Схема базы данных — миграции `server-rs/migrations`, встроенные в бинарник (design.md, D12).
//!
//! `0001_baseline.sql` — схема Liquibase, снятая `server-rs/schema-baseline.sh update`; руками не правится, пока
//! схемой владеет Liquibase. Миграции применяют `athletica serve` и фикстура тестовой базы (`testing`).

use sqlx::migrate::Migrator;

/// Миграции схемы по порядку версий.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
