// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use indexmap::IndexMap;
use serde::Deserialize;
use serde::Serialize;

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Pet as "Pet" {
        pub id: i64,
        pub name: String,
        #[serde(default)]
        pub tag: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        pub nickname: Option<String>,
        pub tags: Vec<String>,
        pub attributes: IndexMap<String, i32>,
    }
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

crate::support::json_object! {
    #[derive(Debug, Clone, PartialEq)]
    pub struct Versioned as "Versioned" {
        #[serde(rename = "schemaVersion", deserialize_with = "crate::support::deserialize_literal_i32::<_, 1>")]
        pub schema_version: i32,
        pub count: u32,
        pub pet: Pet,
        #[serde(deserialize_with = "crate::support::deserialize_string_enum")]
        pub status: Status,
        #[serde(rename = "optionalStatus", default, deserialize_with = "crate::support::deserialize_optional_string_enum")]
        pub optional_status: Option<Status>,
        #[serde(rename = "nullableStatus", deserialize_with = "crate::support::deserialize_optional_string_enum")]
        pub nullable_status: Option<Status>,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Status {
    #[serde(rename = "queued")]
    Queued,
    #[serde(rename = "ready")]
    Ready,
}
