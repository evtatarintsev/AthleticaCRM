//! Настройки вида канала связи и правило адресации — аналог `core/messaging` (`ChannelConfig`,
//! `ChannelConfigJson`, `ChannelAddressing`) и `core/SecretMask.kt`.
//!
//! Конфиг хранится в `channel_integrations.config` (jsonb) записью kotlinx `Json` по умолчанию: дискриминатор
//! `type`, поля в camelCase, значение по умолчанию (пустое имя бота) не пишется. Его читают и Kotlin-воркеры
//! (доставка, опрос Telegram), поэтому формат — тот же.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::enums::ContactType;
use crate::errors::AppError;

/// Настройки вида канала: провайдер-специфичные поля (токены, отправитель) — подтип и есть «вид канала».
/// `Debug` показывает секреты только маской: конфиг не должен попадать в журнал целиком.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChannelConfig {
    /// SMS через Twilio.
    #[serde(rename = "twilio_sms", rename_all = "camelCase")]
    TwilioSms {
        /// Идентификатор аккаунта Twilio.
        account_sid: String,
        /// Токен аккаунта Twilio — секрет.
        auth_token: String,
        /// Номер отправителя.
        from: String,
    },
    /// SMS через SMSC.
    #[serde(rename = "smsc_sms")]
    SmscSms {
        /// Логин SMSC.
        login: String,
        /// Пароль SMSC — секрет.
        password: String,
    },
    /// SMS через SMS Aero с аккаунта и от подписи организации.
    #[serde(rename = "sms_aero_sms", rename_all = "camelCase")]
    SmsAeroSms {
        /// Email аккаунта SMS Aero — логин API.
        email: String,
        /// API-ключ аккаунта SMS Aero — секрет.
        api_key: String,
        /// Подпись (имя отправителя), одобренная в SMS Aero.
        sign: String,
    },
    /// Telegram-бот.
    #[serde(rename = "telegram_bot", rename_all = "camelCase")]
    TelegramBot {
        /// Токен бота из BotFather — секрет.
        bot_token: String,
        /// Имя бота без `@` из `getMe`; пустое — интеграция ещё не проверялась (и не пишется в JSON).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        bot_username: String,
    },
}

impl ChannelConfig {
    /// Конфиг из JSON колонки `channel_integrations.config`; негодный — внутренняя ошибка.
    pub fn from_json(json: &str) -> Result<Self, AppError> {
        serde_json::from_str(json).map_err(|err| AppError::Internal(err.into()))
    }

    /// JSON для колонки `channel_integrations.config` — как `ChannelConfig.toJson()`.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Имя вида канала в журнале аудита — простое имя подкласса Kotlin (`TelegramBot`).
    pub fn kind(&self) -> &'static str {
        match self {
            Self::TwilioSms { .. } => "TwilioSms",
            Self::SmscSms { .. } => "SmscSms",
            Self::SmsAeroSms { .. } => "SmsAeroSms",
            Self::TelegramBot { .. } => "TelegramBot",
        }
    }

    /// Как вид канала находит адрес клиента: SMS — по телефону, бот — по связке.
    pub fn addressing(&self) -> ChannelAddressing {
        match self {
            Self::TwilioSms { .. } | Self::SmscSms { .. } | Self::SmsAeroSms { .. } => {
                ChannelAddressing::ByContact(&[ContactType::Phone])
            }
            Self::TelegramBot { .. } => ChannelAddressing::ByBinding,
        }
    }
}

impl fmt::Debug for ChannelConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TwilioSms {
                account_sid,
                auth_token,
                from,
            } => f
                .debug_struct("TwilioSms")
                .field("account_sid", account_sid)
                .field("auth_token", &secret_mask(auth_token))
                .field("from", from)
                .finish(),
            Self::SmscSms { login, password } => f
                .debug_struct("SmscSms")
                .field("login", login)
                .field("password", &secret_mask(password))
                .finish(),
            Self::SmsAeroSms {
                email,
                api_key,
                sign,
            } => f
                .debug_struct("SmsAeroSms")
                .field("email", email)
                .field("api_key", &secret_mask(api_key))
                .field("sign", sign)
                .finish(),
            Self::TelegramBot {
                bot_token,
                bot_username,
            } => f
                .debug_struct("TelegramBot")
                .field("bot_token", &secret_mask(bot_token))
                .field("bot_username", bot_username)
                .finish(),
        }
    }
}

/// Способ, которым вид канала находит адрес получателя-клиента; единое правило для отправки и проекции
/// доступности каналов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelAddressing {
    /// Прямой канал: адрес — контакт клиента одного из типов (телефон для SMS).
    ByContact(&'static [ContactType]),
    /// Связанный канал: адрес (chat_id) появляется, когда клиент сам написал, и хранится в связке.
    ByBinding,
}

impl ChannelAddressing {
    /// Годится ли контакт типа [kind] адресом получателя.
    pub fn accepts(self, kind: ContactType) -> bool {
        match self {
            Self::ByContact(types) => types.contains(&kind),
            Self::ByBinding => false,
        }
    }

    /// Можно ли написать клиенту: [has_accepted_contact] — есть подходящий контакт, [linked] — есть связка.
    pub fn reachable(self, has_accepted_contact: bool, linked: bool) -> bool {
        match self {
            Self::ByContact(_) => has_accepted_contact,
            Self::ByBinding => linked,
        }
    }
}

/// Маска секрета: `••••` и последние 4 символа; секрет короче 12 символов маскируется полностью.
pub fn secret_mask(secret: &str) -> String {
    let count = secret.chars().count();
    if count >= 12 {
        let tail: String = secret.chars().skip(count - 4).collect();
        format!("••••{tail}")
    } else {
        "••••".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_matches_kotlinx_default_json() {
        let bot = ChannelConfig::TelegramBot {
            bot_token: "1:t".into(),
            bot_username: String::new(),
        };
        assert_eq!(bot.to_json(), r#"{"type":"telegram_bot","botToken":"1:t"}"#);
        let named = ChannelConfig::TelegramBot {
            bot_token: "1:t".into(),
            bot_username: "club_bot".into(),
        };
        assert_eq!(
            named.to_json(),
            r#"{"type":"telegram_bot","botToken":"1:t","botUsername":"club_bot"}"#
        );
        let aero = ChannelConfig::SmsAeroSms {
            email: "a@b".into(),
            api_key: "k".into(),
            sign: "S".into(),
        };
        assert_eq!(
            aero.to_json(),
            r#"{"type":"sms_aero_sms","email":"a@b","apiKey":"k","sign":"S"}"#
        );
        let twilio = ChannelConfig::from_json(
            r#"{"type":"twilio_sms","accountSid":"sid","authToken":"tok","from":"+1"}"#,
        )
        .unwrap();
        assert_eq!(twilio.kind(), "TwilioSms");
        assert_eq!(
            ChannelConfig::from_json(r#"{"type":"telegram_bot","botToken":"1:t"}"#).unwrap(),
            bot
        );
        assert!(ChannelConfig::from_json(r#"{"type":"in_app"}"#).is_err());
    }

    #[test]
    fn debug_and_mask_hide_secrets() {
        let bot = ChannelConfig::TelegramBot {
            bot_token: "123456:secret-token".into(),
            bot_username: "b".into(),
        };
        let debug = format!("{bot:?}");
        assert!(!debug.contains("secret"), "{debug}");
        assert_eq!(secret_mask("123456:secret-token"), "••••oken");
        assert_eq!(secret_mask("short"), "••••");
        assert_eq!(secret_mask("12345678901"), "••••");
        assert_eq!(secret_mask("123456789012"), "••••9012");
    }

    #[test]
    fn addressing_by_kind() {
        let sms = ChannelConfig::SmscSms {
            login: "l".into(),
            password: "p".into(),
        }
        .addressing();
        assert!(sms.accepts(ContactType::Phone));
        assert!(!sms.accepts(ContactType::Telegram));
        assert!(sms.reachable(true, false));
        let bot = ChannelAddressing::ByBinding;
        assert!(!bot.accepts(ContactType::Telegram));
        assert!(!bot.reachable(true, false));
        assert!(bot.reachable(false, true));
    }
}
