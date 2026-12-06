// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use serde::Deserialize;
use serde::Serialize;

/// A client of the club.
/// Archived clients are hidden from lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Client {
    /// Full name.
    pub name: String,
    /// Comment with */ inside
    #[serde(default)]
    pub note: Option<String>,
}

/// Client level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Level {
    /// Beginner.
    #[serde(rename = "LOW")]
    Low,
    #[serde(rename = "HIGH")]
    High,
}
