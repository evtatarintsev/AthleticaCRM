// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use indexmap::IndexMap;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pet {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub nickname: Option<String>,
    pub tags: Vec<String>,
    pub attributes: IndexMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dog {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub nickname: Option<String>,
    pub tags: Vec<String>,
    pub attributes: IndexMap<String, i32>,
    pub breed: String,
}
