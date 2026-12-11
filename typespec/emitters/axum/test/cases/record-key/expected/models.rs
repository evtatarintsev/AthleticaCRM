// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use indexmap::IndexMap;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub positions: IndexMap<String, i32>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub overrides: Option<IndexMap<String, i32>>,
}
