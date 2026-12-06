//! Тексты кабинета клиента.

use crate::Text;

/// Клиент не найден или аккаунту не подключён — `Messages.ClientNotFound`.
pub const CLIENT_NOT_FOUND: Text = Text {
    ru: "Клиент не найден",
    en: "Client not found",
};
