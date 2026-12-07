//! Тексты переписки и каналов связи (`Messages.kt`) и сообщения бота связанного канала (`BotMessages.kt`).

use crate::{Lang, Text};

/// `Messages.ChatNotFound`.
pub const CHAT_NOT_FOUND: Text = Text {
    ru: "Чат не найден",
    en: "Chat not found",
};

/// `Messages.InvalidTimestamp`.
pub const INVALID_TIMESTAMP: Text = Text {
    ru: "Неверный формат момента времени",
    en: "Invalid timestamp format",
};

/// `Messages.ChatAlreadyLinked`.
pub const CHAT_ALREADY_LINKED: Text = Text {
    ru: "Чат уже привязан к клиенту",
    en: "This chat is already linked to a client",
};

/// `Messages.TelegramTokenInvalid`.
pub const TELEGRAM_TOKEN_INVALID: Text = Text {
    ru: "Telegram не принял токен бота — проверьте его в BotFather",
    en: "Telegram rejected the bot token — check it in BotFather",
};

/// `Messages.TelegramUnavailable`.
pub const TELEGRAM_UNAVAILABLE: Text = Text {
    ru: "Telegram сейчас недоступен — попробуйте сохранить позже",
    en: "Telegram is unavailable right now — try saving later",
};

/// `Messages.TelegramBotInUse`.
pub const TELEGRAM_BOT_IN_USE: Text = Text {
    ru: "Этот бот уже подключён к другому каналу",
    en: "This bot is already connected to another channel",
};

/// `Messages.SmsAeroFieldsRequired`.
pub const SMS_AERO_FIELDS_REQUIRED: Text = Text {
    ru: "Укажите email, API-ключ и подпись SMS Aero",
    en: "Enter the SMS Aero email, API key and sender name",
};

/// `Messages.SmsAeroAuthInvalid`.
pub const SMS_AERO_AUTH_INVALID: Text = Text {
    ru: "Неверный email или API-ключ SMS Aero",
    en: "Invalid SMS Aero email or API key",
};

/// `Messages.SmsAeroSignNotFound` — подписи [sign] нет в аккаунте.
pub fn sms_aero_sign_not_found(lang: Lang, sign: &str) -> String {
    match lang {
        Lang::Ru => {
            format!("Подписи {sign} нет в аккаунте SMS Aero — добавьте её в кабинете SMS Aero")
        }
        Lang::En => format!(
            "Sender name {sign} is not in the SMS Aero account — add it in the SMS Aero dashboard"
        ),
    }
}

/// `Messages.SmsAeroSignNotApproved` — подпись [sign] ещё на модерации.
pub fn sms_aero_sign_not_approved(lang: Lang, sign: &str) -> String {
    match lang {
        Lang::Ru => format!("Подпись {sign} ещё не одобрена в SMS Aero"),
        Lang::En => format!("Sender name {sign} is not approved in SMS Aero yet"),
    }
}

/// `Messages.SmsAeroUnavailable`.
pub const SMS_AERO_UNAVAILABLE: Text = Text {
    ru: "SMS Aero сейчас недоступен — попробуйте позже",
    en: "SMS Aero is unavailable right now — try again later",
};

/// `Messages.SmsAeroRejected` — SMS Aero отклонил сообщение по причине [reason].
pub fn sms_aero_rejected(lang: Lang, reason: &str) -> String {
    match lang {
        Lang::Ru => format!("SMS Aero отклонил сообщение: {reason}"),
        Lang::En => format!("SMS Aero rejected the message: {reason}"),
    }
}

/// `Messages.SmsAeroNoResponse`.
pub const SMS_AERO_NO_RESPONSE: Text = Text {
    ru: "SMS Aero не ответил вовремя — сообщение могло уйти, проверьте его в кабинете SMS Aero",
    en: "SMS Aero did not respond in time — the message may have been sent, check it in the SMS Aero dashboard",
};

/// `Messages.SmsAeroNoFunds`.
pub const SMS_AERO_NO_FUNDS: Text = Text {
    ru: "Недостаточно средств на балансе SMS Aero",
    en: "Insufficient funds on the SMS Aero balance",
};

/// `Messages.SmsAeroIpForbidden`.
pub const SMS_AERO_IP_FORBIDDEN: Text = Text {
    ru: "IP-адрес сервера не в белом списке SMS Aero — проверьте настройки в кабинете SMS Aero",
    en: "The server IP address is not in the SMS Aero allowlist — check the SMS Aero dashboard settings",
};

/// `Messages.ChannelProviderMismatch`.
pub const CHANNEL_PROVIDER_MISMATCH: Text = Text {
    ru: "Провайдера канала изменить нельзя",
    en: "The channel provider cannot be changed",
};

/// Тексты, которые бот связанного канала пишет клиенту, и заглушки вложений во входящих (`BotMessages`).
/// Пишет их опрос Telegram (`server::workers::telegram`).
pub mod bot {
    use crate::{Lang, Text};

    /// Приветствие с просьбой поделиться номером.
    pub const WELCOME: Text = Text {
        ru: "Здравствуйте! Чтобы мы узнали вас, поделитесь, пожалуйста, своим номером телефона — кнопка ниже.",
        en: "Hello! To help us recognise you, please share your phone number using the button below.",
    };

    /// Текст кнопки запроса контакта.
    pub const SHARE_CONTACT_BUTTON: Text = Text {
        ru: "Поделиться номером",
        en: "Share phone number",
    };

    /// Повторная просьба после пересланного чужого контакта.
    pub const FOREIGN_CONTACT: Text = Text {
        ru: "Это чужой контакт. Поделитесь, пожалуйста, своим номером — кнопка ниже.",
        en: "This is someone else's contact. Please share your own number using the button below.",
    };

    /// Подтверждение автоматической привязки: данные клиента не раскрываются.
    pub const LINKED: Text = Text {
        ru: "Спасибо, мы вас узнали! Пишите сюда — вам ответят сотрудники.",
        en: "Thank you, we've recognised you! Write here and our staff will reply.",
    };

    /// Ответ на присланный номер, который не удалось сопоставить автоматически.
    pub const PHONE_RECEIVED: Text = Text {
        ru: "Спасибо! Номер получен, сотрудники скоро с вами свяжутся.",
        en: "Thank you! We've got your number, our staff will contact you soon.",
    };

    /// Заглушка вложения во входящем: `[вложение: <вид>]`.
    pub fn attachment(lang: Lang, kind: &str) -> String {
        match lang {
            Lang::Ru => format!("[вложение: {kind}]"),
            Lang::En => format!("[attachment: {kind}]"),
        }
    }

    /// Вид вложения: фото.
    pub const ATTACHMENT_PHOTO: Text = Text {
        ru: "фото",
        en: "photo",
    };

    /// Вид вложения: видео.
    pub const ATTACHMENT_VIDEO: Text = Text {
        ru: "видео",
        en: "video",
    };

    /// Вид вложения: голосовое сообщение.
    pub const ATTACHMENT_VOICE: Text = Text {
        ru: "голосовое",
        en: "voice message",
    };

    /// Вид вложения: аудио.
    pub const ATTACHMENT_AUDIO: Text = Text {
        ru: "аудио",
        en: "audio",
    };

    /// Вид вложения: документ.
    pub const ATTACHMENT_DOCUMENT: Text = Text {
        ru: "документ",
        en: "document",
    };

    /// Вид вложения: стикер.
    pub const ATTACHMENT_STICKER: Text = Text {
        ru: "стикер",
        en: "sticker",
    };

    /// Вид вложения: геопозиция.
    pub const ATTACHMENT_LOCATION: Text = Text {
        ru: "геопозиция",
        en: "location",
    };

    /// Вид вложения: прочее.
    pub const ATTACHMENT_OTHER: Text = Text {
        ru: "прочее",
        en: "other",
    };
}
