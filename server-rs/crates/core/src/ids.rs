//! Типобезопасные идентификаторы сущностей — аналог `core/entityids` и `TaskId`.
//!
//! Свой newtype над [`Uuid`] на каждую сущность: `ClientId` не подставить вместо `GroupId`. Инвариантов
//! нет — любой UUID валиден, поэтому поле открыто. В JSON и в БД — как сам UUID.

use uuid::Uuid;

/// Объявляет ID-тип сущности: newtype над [`Uuid`] с serde, sqlx, `Display` и генерацией UUIDv7.
macro_rules! entity_id {
    ($($(#[$doc:meta])* $name:ident;)+) => {$(
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord,
            serde::Serialize, serde::Deserialize, sqlx::Type,
        )]
        #[serde(transparent)]
        #[sqlx(transparent)]
        pub struct $name(pub Uuid);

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
}
