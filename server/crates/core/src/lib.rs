//! Ядро: ID-типы, `Money`, умные конструкторы, `AppError`, `Clock`, `Lang`, контексты запроса и права.
//!
//! Ни от одного крейта workspace не зависит (design.md, D2).

pub mod audit;
pub mod auth;
pub mod clock;
pub mod customfields;
pub mod enums;
pub mod errors;
pub mod ids;
pub mod journal_window;
pub mod lang;
pub mod messaging;
pub mod money;
pub mod period;
pub mod permissions;
pub mod schema;
pub mod subscription;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod time;
pub mod values;
