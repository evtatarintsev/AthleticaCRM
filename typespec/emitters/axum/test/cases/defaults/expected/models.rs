// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use indexmap::IndexMap;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Paging {
    #[serde(default = "default_paging_limit")]
    pub limit: i32,
    #[serde(default)]
    pub offset: i64,
}

impl Default for Paging {
    fn default() -> Self {
        Self {
            limit: 50,
            offset: 0,
        }
    }
}

fn default_paging_limit() -> i32 {
    50
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Query {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default = "default_query_ratio")]
    pub ratio: f64,
    #[serde(default = "default_query_sort")]
    pub sort: Sort,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_query_columns")]
    pub columns: Vec<String>,
    #[serde(default)]
    pub mapping: IndexMap<String, String>,
    #[serde(default)]
    pub paging: Paging,
    #[serde(default)]
    pub plain: Option<String>,
}

fn default_query_ratio() -> f64 {
    1.0
}

fn default_query_sort() -> Sort {
    Sort::Desc
}

fn default_query_columns() -> Vec<String> {
    vec![String::from("a"), String::from("b")]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sort {
    #[serde(rename = "asc")]
    Asc,
    #[serde(rename = "desc")]
    Desc,
}
