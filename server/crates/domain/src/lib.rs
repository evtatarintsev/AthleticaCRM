//! Агрегаты, репозитории и `usecases` — запись.
//!
//! Не зависит от `api`: домен не знает схем запросов и ответов (design.md, D2). Функции принимают
//! контекст запроса и соединение явными первыми аргументами — `(ctx, tx, …)`; транзакцию открывает
//! реализация `XxxApi` (design.md, D6). Агрегат — структура с методами-командами, репозиторий — свободные
//! функции модуля, без трейтов с единственной реализацией (D7).

pub mod attendance;
pub mod attendance_control;
pub mod attendance_labels;
pub mod audit;
pub mod auth;
pub mod branches;
pub mod business_processes;
pub mod cash_accounts;
pub mod cash_operations;
pub mod channels;
pub mod client_contacts;
pub mod client_import;
pub mod client_notes;
pub mod client_payments;
pub mod clientapp;
pub mod clients;
pub mod conversations;
pub mod custom_fields;
pub mod deliveries;
pub mod disciplines;
pub mod employees;
pub mod enrollments;
pub mod events;
pub mod groups;
pub mod halls;
pub mod inbound;
pub mod lead_sources;
pub mod ledger;
pub mod mail;
pub mod medical_certificates;
pub mod memberships;
pub mod messaging;
pub mod notifications;
pub mod org;
pub mod org_balance;
pub mod passwords;
pub mod payments;
pub mod profile;
pub mod roles;
pub mod sales;
pub mod schedule_sync;
pub mod sessions;
pub mod storage;
pub mod tariffs;
pub mod tasks;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
pub mod uploads;
pub mod widgets;
