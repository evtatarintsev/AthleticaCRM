//! Канонические определения графов бизнес-процессов и расположение узлов.

use std::collections::BTreeMap;

use athletica_core::errors::AppError;
use athletica_core::ids::BusinessProcessNodeId;
use serde::de::value::StringDeserializer;
use serde::de::{DeserializeSeed, MapAccess};
use serde::{Deserialize, Deserializer, Serialize};

/// Выводит формат хранения из одного объявления и ограничивает чтение объектами.
macro_rules! object_model {
    (
        $remote:literal, [$($serde:tt)*],
        $(#[$attr:meta])*
        pub $kind:ident $name:ident $(<$param:ident $(= $default:ty)?>)?
        { $($fields:tt)* }
    ) => {
        $(#[$attr])*
        #[derive(serde::Serialize)]
        #[serde($($serde)*)]
        pub $kind $name $(<$param $(= $default)?>)? { $($fields)* }

        impl<'de $(, $param: serde::Deserialize<'de>)?> serde::Deserialize<'de>
            for $name $(<$param>)?
        {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                deserializer.deserialize_map($crate::business_processes::ObjectVisitor::<Self>(
                    std::marker::PhantomData,
                ))
            }
        }

        impl<'de $(, $param: serde::Deserialize<'de>)?> serde::de::Visitor<'de>
            for $crate::business_processes::ObjectVisitor<$name $(<$param>)?>
        {
            type Value = $name $(<$param>)?;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("объект с именованными полями")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                #[derive(serde::Deserialize)]
                #[serde(remote = $remote, $($serde)*)]
                $kind Fields $(<$param>)? { $($fields)* }

                let map = $crate::business_processes::StringTag { map, is_tag: false };
                Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
    };
}

/// Передаёт выводимому декодеру только поля уже распознанного объекта.
struct ObjectVisitor<T>(std::marker::PhantomData<T>);

/// Проверяет тип дискриминатора до того, как Serde интерпретирует его как вариант перечисления.
struct StringTag<M> {
    map: M,
    is_tag: bool,
}

impl<'de, M: MapAccess<'de>> MapAccess<'de> for StringTag<M> {
    type Error = M::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, M::Error> {
        let Some(key) = self.map.next_key::<String>()? else {
            return Ok(None);
        };
        self.is_tag = key == "type";
        seed.deserialize(StringDeserializer::new(key)).map(Some)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, M::Error> {
        if self.is_tag {
            let tag: String = self.map.next_value()?;
            return seed.deserialize(StringDeserializer::new(tag));
        }
        self.map.next_value_seed(seed)
    }
}

/// Перечисление со строковым представлением и единым списком имён для чтения и записи.
macro_rules! string_enum {
    ($remote:literal, [$($serde:tt)*], $(#[$attr:meta])* pub enum $name:ident { $($variants:tt)* }) => {
        $(#[$attr])*
        #[derive(serde::Serialize)]
        #[serde($($serde)*)]
        pub enum $name { $($variants)* }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                #[derive(serde::Deserialize)]
                #[serde(remote = $remote, $($serde)*)]
                enum Variants { $($variants)* }

                let name = <String as serde::Deserialize>::deserialize(deserializer)?;
                Variants::deserialize(serde::de::value::StringDeserializer::new(name))
            }
        }
    };
}

/// Ограничивает чтение общего перечисления `core` его строковым представлением.
fn deserialize_string_enum<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(StringDeserializer::new(String::deserialize(deserializer)?))
}

pub mod bindings;
pub mod conditions;
pub mod context;
pub mod drafts;
pub mod evaluation;
pub mod nodes;
pub mod preparation;
pub mod preview;
pub mod publication;
pub mod registry;
pub mod runs;
pub mod templates;
pub mod validation;

use self::nodes::{DraftNode, PublishedNode};

/// Версия формата определения, общая для черновика и опубликованного графа.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub enum SchemaVersion {
    /// Первая версия формата.
    V1,
}

impl TryFrom<u32> for SchemaVersion {
    type Error = AppError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        athletica_core::ensure!(
            value == 1,
            "UNSUPPORTED_BUSINESS_PROCESS_SCHEMA_VERSION",
            "Версия формата бизнес-процесса не поддерживается"
        );
        Ok(Self::V1)
    }
}

impl From<SchemaVersion> for u32 {
    fn from(value: SchemaVersion) -> Self {
        match value {
            SchemaVersion::V1 => 1,
        }
    }
}

string_enum! {
    "EventType", [rename_all = "PascalCase"],
    /// Событие, для которого организация может определить реакцию.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum EventType {
        /// Срок активного абонемента истёк.
        MembershipExpired,
    }
}

object_model! {
    "DraftDefinition", [rename_all = "camelCase", deny_unknown_fields],
    /// Редактируемый граф с возможностью сохранить незаполненные настройки и переходы.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DraftDefinition {
        /// Версия формата.
        pub schema_version: SchemaVersion,
        /// Событие начала процесса.
        pub event_type: EventType,
        /// Начальный узел, если он задан.
        pub start_node_id: Option<BusinessProcessNodeId>,
        /// Узлы с их настройками и переходами.
        pub nodes: Vec<DraftNode>,
    }
}

object_model! {
    "PublishedDefinition", [rename_all = "camelCase", deny_unknown_fields],
    /// Граф со всеми обязательными полями для опубликованной версии.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PublishedDefinition {
        /// Версия формата.
        pub schema_version: SchemaVersion,
        /// Событие начала процесса.
        pub event_type: EventType,
        /// Начальный узел.
        pub start_node_id: BusinessProcessNodeId,
        /// Узлы с их настройками и переходами.
        pub nodes: Vec<PublishedNode>,
    }
}

object_model! {
    "Layout", [deny_unknown_fields],
    /// Отдельный документ с координатами узлов и положением камеры.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct Layout {
        /// Позиции узлов по их идентификаторам.
        pub positions: BTreeMap<BusinessProcessNodeId, Position>,
        /// Сохранённое положение камеры, если оно задано.
        pub viewport: Option<Viewport>,
    }
}

object_model! {
    "Position", [deny_unknown_fields],
    /// Позиция узла на канве.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Position {
        /// Горизонтальная координата.
        pub x: f64,
        /// Вертикальная координата.
        pub y: f64,
    }
}

object_model! {
    "Viewport", [deny_unknown_fields],
    /// Положение и масштаб камеры.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Viewport {
        /// Смещение по горизонтали.
        pub x: f64,
        /// Смещение по вертикали.
        pub y: f64,
        /// Масштаб канвы.
        pub zoom: f64,
    }
}

#[cfg(test)]
mod step_tests;
#[cfg(test)]
mod tests;
