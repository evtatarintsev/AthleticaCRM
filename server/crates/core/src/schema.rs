//! Схема базы данных — миграции `server/migrations`, встроенные в бинарник (design.md, D12).
//!
//! `0001_baseline.sql` — схема Liquibase Kotlin-сервера (`pg_dump --schema-only`); с задачи 14.4 не меняется
//! (её контрольная сумма записана в развёрнутых базах), новые изменения схемы — следующими файлами. Миграции
//! применяют `athletica serve` и фикстура тестовой базы (`testing`).

use sqlx::migrate::Migrator;

/// Миграции схемы по порядку версий.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
