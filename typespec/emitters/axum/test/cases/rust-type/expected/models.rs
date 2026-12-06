// Сгенерировано эмиттером typespec-axum-emitter из спеки TypeSpec; не редактировать.
//! Модели запросов и ответов спеки.

use example::Level;
use example::channels::Off;
use example::ids::ClientId;
use example::money::Money;
use example::shapes::Shape;
use serde::Deserialize;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Client {
    pub id: ClientId,
    #[serde(deserialize_with = "Option::deserialize")]
    pub manager: Option<ClientId>,
    pub balance: Money,
    pub level: Level,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sms {
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub shapes: Vec<Shape>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Channel {
    #[serde(rename = "sms")]
    Sms(Sms),
    #[serde(rename = "off")]
    Off(Off),
}
