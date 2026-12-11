//! Проекции для экранов — чтение; возвращают модели `api`.
//!
//! Не зависит от `domain`: проекция — SQL по таблицам, а не агрегаты (design.md, D2). Проекция — функция
//! `(ctx, conn, …) -> Result<Модель, AppError>` с одним SQL (и `COUNT` для пагинации) и скоупом по
//! организации, без трейта (D7); модули — по разделам фронтенда.

pub mod attendance;
pub mod audit;
pub mod business_processes;
pub mod cash_accounts;
pub mod channels;
pub mod client_import;
pub mod clientapp;
pub mod clientapp_admin;
pub mod clients;
pub mod employees;
pub mod finance;
pub mod groups;
pub mod home;
pub mod memberships;
pub mod messaging;
pub mod org_balance;
pub mod profile;
pub mod refdata;
pub mod reports;
pub mod sales;
pub mod schedule;
mod session_sql;
pub mod sessions;
pub mod sport_catalog;
pub mod tariffs;
pub mod tasks;
pub mod uploads;
pub mod widgets;

#[cfg(test)]
mod testing;

pub mod platform_admin;
