//! Агрегаты, репозитории и `usecases` — запись.
//!
//! Не зависит от `api`: домен не знает схем запросов и ответов (design.md, D2). Функции принимают
//! контекст запроса и соединение явными первыми аргументами — `(ctx, tx, …)`; транзакцию открывает
//! реализация `XxxApi` (design.md, D6). Агрегат — структура с методами-командами, репозиторий — свободные
//! функции модуля, без трейтов с единственной реализацией (D7).

pub mod attendance_labels;
pub mod audit;
pub mod branches;
pub mod custom_fields;
pub mod disciplines;
pub mod employees;
pub mod halls;
pub mod lead_sources;
pub mod mail;
pub mod org;
pub mod passwords;
pub mod profile;
pub mod roles;
pub mod storage;
pub mod uploads;
