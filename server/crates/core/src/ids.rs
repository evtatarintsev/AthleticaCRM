//! Типобезопасные идентификаторы сущностей — аналог `core/entityids` и `TaskId`.
//!
//! Свой newtype над [`Uuid`] на каждую сущность: `ClientId` не подставить вместо `GroupId`. Инвариантов
//! нет — любой UUID валиден, поэтому поле открыто. В JSON и в БД — как сам UUID.
//!
//! JSON читается строго, как `kotlin.uuid.Uuid.parse`: 36 символов с дефисами или 32 шестнадцатеричные
//! цифры в любом регистре; `{…}` и `urn:uuid:…`, которые принимает serde крейта `uuid`, — ошибка.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// UUID из строки [input] в форматах, которые принимает Kotlin `Uuid.parse`; иначе `None`.
pub fn parse_uuid(input: &str) -> Option<Uuid> {
    let bytes = input.as_bytes();
    let shape = match bytes.len() {
        32 => bytes.iter().all(u8::is_ascii_hexdigit),
        36 => bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_hexdigit(),
        }),
        _ => false,
    };
    shape.then(|| Uuid::try_parse(input).ok()).flatten()
}

/// Пишет UUID [value] строкой с дефисами в нижнем регистре, как Kotlin.
fn serialize_uuid<S: Serializer>(value: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&value.hyphenated())
}

/// Читает UUID строго в форматах [`parse_uuid`].
fn deserialize_uuid<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Uuid, D::Error> {
    let raw = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
    parse_uuid(&raw).ok_or_else(|| serde::de::Error::custom(format!("invalid UUID: {raw:?}")))
}

/// Объявляет ID-тип сущности: newtype над [`Uuid`] с serde, sqlx, `Display` и генерацией UUIDv7.
macro_rules! entity_id {
    ($($(#[$doc:meta])* $name:ident;)+) => {$(
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, sqlx::Type,
        )]
        #[sqlx(transparent)]
        pub struct $name(pub Uuid);

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serialize_uuid(&self.0, serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                deserialize_uuid(deserializer).map(Self)
            }
        }

        impl $name {
            /// Новый идентификатор UUIDv7 (монотонно возрастает, подходит для первичного ключа).
            pub fn generate() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }

        impl From<$name> for Uuid {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    )+};
}

entity_id! {
    /// Идентификатор метки посещаемости.
    AttendanceLabelId;
    /// Идентификатор сессии входа сотрудника.
    AuthSessionId;
    /// Идентификатор филиала.
    BranchId;
    /// Идентификатор бизнес-процесса.
    BusinessProcessId;
    /// Идентификатор опубликованной версии бизнес-процесса.
    BusinessProcessVersionId;
    /// Устойчивый идентификатор узла графа бизнес-процесса.
    BusinessProcessNodeId;
    /// Идентификатор запуска бизнес-процесса.
    BusinessProcessRunId;
    /// Идентификатор шага запуска бизнес-процесса.
    BusinessProcessStepId;
    /// Идентификатор конкретного окончательного отказа шага бизнес-процесса.
    BusinessProcessFailureId;
    /// Идентификатор кассы (места хранения денег).
    CashAccountId;
    /// Идентификатор статьи ДДС.
    CashArticleId;
    /// Идентификатор связки «канальный адрес ↔ клиент» в рамках интеграции.
    ChannelBindingId;
    /// Идентификатор настроенной интеграции канала связи организации.
    ChannelIntegrationId;
    /// Идентификатор доступа к кабинету по паре «клиент — номер телефона».
    ClientAppAccessId;
    /// Идентификатор аккаунта кабинета клиента.
    ClientAppAccountId;
    /// Идентификатор сессии кабинета клиента.
    ClientAppSessionId;
    /// Идентификатор контакта клиента.
    ClientContactId;
    /// Идентификатор документа клиента.
    ClientDocId;
    /// Идентификатор клиента.
    ClientId;
    /// Идентификатор заметки о клиенте.
    ClientNoteId;
    /// Идентификатор диалога с клиентом.
    ConversationId;
    /// Идентификатор определения кастомного поля.
    CustomFieldDefinitionId;
    /// Идентификатор виджета главной страницы.
    DashboardWidgetId;
    /// Идентификатор доставки сообщения в конкретный канал.
    DeliveryId;
    /// Идентификатор дисциплины.
    DisciplineId;
    /// Идентификатор сотрудника.
    EmployeeId;
    /// Идентификатор записи клиента в группу.
    EnrollmentId;
    /// Идентификатор группы.
    GroupId;
    /// Идентификатор зала.
    HallId;
    /// Идентификатор сырого входящего сообщения (до разбора и привязки к диалогу).
    InboundReceiptId;
    /// Идентификатор источника лида.
    LeadSourceId;
    /// Идентификатор счёта главной книги.
    LedgerAccountId;
    /// Идентификатор проводки главной книги.
    LedgerTransactionId;
    /// Идентификатор абонемента.
    MembershipId;
    /// Идентификатор сообщения в диалоге.
    MessageId;
    /// Идентификатор уведомления.
    NotificationId;
    /// Идентификатор адреса почты организации.
    OrgEmailId;
    /// Идентификатор организации.
    OrgId;
    /// Идентификатор продажи.
    SaleId;
    /// Идентификатор позиции продажи.
    SaleItemId;
    /// Идентификатор виджета расписания.
    ScheduleWidgetId;
    /// Идентификатор занятия.
    SessionId;
    /// Идентификатор версии слота расписания.
    SlotId;
    /// Идентификатор тарифа.
    TariffPlanId;
    /// Идентификатор задачи.
    TaskId;
    /// Идентификатор загруженного файла.
    UploadId;
    /// Идентификатор пользователя.
    UserId;
    /// UUID без типа сущности — `Uuid` спеки (`kotlin.uuid.Uuid`): разбирается так же строго, как ID.
    RawUuid;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_plain_uuid() {
        let id = SlotId::from(Uuid::parse_str("0195f1a0-0000-7000-8000-000000000001").unwrap());
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, r#""0195f1a0-0000-7000-8000-000000000001""#);
        assert_eq!(serde_json::from_str::<SlotId>(&json).unwrap(), id);
        assert_eq!(id.to_string(), "0195f1a0-0000-7000-8000-000000000001");
    }

    #[test]
    fn generated_ids_are_v7_and_increase() {
        let first = GroupId::generate();
        let second = GroupId::generate();
        assert_eq!(first.0.get_version_num(), 7);
        assert!(first < second);
    }

    #[test]
    fn rejects_non_uuid() {
        assert!(serde_json::from_str::<OrgId>(r#""not-a-uuid""#).is_err());
    }

    #[test]
    fn parses_like_kotlin() {
        let id = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
        for ok in [
            id,
            "0190A1B2-C3D4-7E5F-8A9B-0C1D2E3F4A5B",
            "0190a1b2c3d47e5f8a9b0c1d2e3f4a5b",
        ] {
            assert_eq!(parse_uuid(ok).unwrap().to_string(), id, "{ok}");
        }
        for bad in [
            "{0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b}",
            "urn:uuid:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
            "0190a1b2-c3d47e5f-8a9b-0c1d2e3f4a5b-",
            " 0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
        ] {
            assert!(parse_uuid(bad).is_none(), "{bad}");
            assert!(
                serde_json::from_value::<RawUuid>(bad.into()).is_err(),
                "{bad}"
            );
        }
    }
}
