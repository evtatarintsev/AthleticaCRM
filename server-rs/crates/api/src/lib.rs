//! Код API из спеки `typespec/main.tsp`: модели, трейты `XxxApi` и роутеры `xxx_routes()`.
//!
//! [`generated`] пишет эмиттер `typespec/emitters/axum` (`mise run generate`), руками не редактируется;
//! [`support`] — его рукописная опора: [`support::Call`], разбор запроса и ответы.

pub mod support;

// Сгенерированный код: документация — doc-комментарии спеки (у большинства схем их нет), имена — из спеки,
// формат — эмиттера, не rustfmt; см. «Сгенерированный код» в server-rs/README.md.
#[rustfmt::skip]
#[allow(
    missing_docs,
    clippy::too_many_arguments,
    clippy::large_enum_variant,
    clippy::enum_variant_names,
    clippy::upper_case_acronyms
)]
pub mod generated;
