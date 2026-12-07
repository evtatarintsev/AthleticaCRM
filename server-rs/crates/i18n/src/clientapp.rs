//! Тексты кабинета клиента и управления им из CRM. Ошибки доступа (`CLIENT_APP_ACCESS_CHANGED` перехода,
//! `CLIENT_APP_REMIND_TOO_SOON`) Kotlin пишет по-русски при любом языке.

use crate::{Lang, Text};

/// Клиент не найден или аккаунту не подключён — `Messages.ClientNotFound`.
pub use crate::clients::CLIENT_NOT_FOUND;

/// `INVALID_PHONE`: номер из запроса не номер — `Messages.ClientAppInvalidPhone`.
pub const CLIENT_APP_INVALID_PHONE: Text = Text {
    ru: "Проверьте номер телефона",
    en: "Check the phone number",
};

/// `CLIENT_APP_INVITATION_NOT_FOUND`: приглашения организации для номера нет.
pub const CLIENT_APP_INVITATION_NOT_FOUND: Text = Text {
    ru: "Приглашение больше не действует",
    en: "The invitation is no longer valid",
};

/// Заголовок задачи после «Это не я» в кабинете.
pub const CLIENT_APP_NOT_ME_TASK_TITLE: Text = Text {
    ru: "Проверьте номер телефона",
    en: "Check the phone number",
};

/// Описание задачи после «Это не я»: номер [phone] (цифры), владелец которого отказался от приглашения.
pub fn client_app_not_me_task_description(lang: Lang, phone: &str) -> String {
    match lang {
        Lang::Ru => format!(
            "Владелец номера +{phone} сообщил в кабинете, что приглашение не для него. Проверьте номер в карточке клиента и пригласите клиента снова."
        ),
        Lang::En => format!(
            "The owner of +{phone} reported in the client cabinet that the invitation is not for them. Check the number in the client card and invite the client again."
        ),
    }
}

/// Текст приглашения в кабинет от организации [org] со ссылкой [url], без данных клиента.
pub fn client_app_invitation(lang: Lang, org: &str, url: &str) -> String {
    match lang {
        Lang::Ru => format!(
            "{org} приглашает вас в личный кабинет: расписание, абонементы и баланс. Вход по номеру телефона: {url}"
        ),
        Lang::En => format!(
            "{org} invites you to the client cabinet: schedule, memberships and balance. Sign in with your phone number: {url}"
        ),
    }
}

/// `CLIENT_APP_DISABLED`: кабинет в организации выключен, приглашать нельзя.
pub const CLIENT_APP_DISABLED: Text = Text {
    ru: "Клиентский кабинет выключен — включите его в настройках",
    en: "The client cabinet is disabled — enable it in the settings",
};

/// `CLIENT_APP_CURRENCY_UNSUPPORTED`: кабинет — только организациям в рублях.
pub const CLIENT_APP_CURRENCY_UNSUPPORTED: Text = Text {
    ru: "Кабинет клиента пока доступен только организациям с валютой рубль",
    en: "The client portal is only available to organizations in roubles for now",
};

/// `CLIENT_APP_BALANCE_BELOW_THRESHOLD`: долг организации дошёл до порога.
pub const CLIENT_APP_BALANCE_BELOW_THRESHOLD: Text = Text {
    ru: "Пополните баланс: при долге до порога клиенты не могут войти в кабинет",
    en: "Top up the balance: clients cannot sign in while the debt is at the limit",
};

/// `PERMISSION_DENIED`: нет права `CAN_MANAGE_CLIENT_APP`.
pub const CLIENT_APP_MANAGE_DENIED: Text = Text {
    ru: "Недостаточно прав для управления клиентским кабинетом",
    en: "You do not have permission to manage the client cabinet",
};

/// `CLIENT_APP_ACCESS_CHANGED` действия из карточки: номера нет у клиента или статус не тот.
pub const CLIENT_APP_PHONE_ACTION_UNAVAILABLE: Text = Text {
    ru: "Действие недоступно для этого номера — обновите страницу",
    en: "This action is not available for the number — refresh the page",
};

/// `CLIENT_APP_ABSENCE_NOTICE_CLOSED`: «Не придём» недоступно.
pub const CLIENT_APP_ABSENCE_NOTICE_CLOSED: Text = Text {
    ru: "Предупредить уже нельзя: занятие началось, отменено или проведено",
    en: "It is too late to notify: the session has started, was cancelled or completed",
};

/// `CLIENT_APP_ACCESS_CHANGED` перехода доступа: статус изменился в другом запросе (по-русски, как в Kotlin).
pub const CLIENT_APP_ACCESS_CHANGED: &str = "Статус доступа изменился, обновите страницу";

/// `CLIENT_APP_REMIND_TOO_SOON` (по-русски, как в Kotlin).
pub const CLIENT_APP_REMIND_TOO_SOON: &str = "Напомнить о приглашении можно не чаще раза в сутки";

/// Заголовок задачи на подтверждение справки, загруженной клиентом.
pub const MEDICAL_CERTIFICATE_TASK_TITLE: Text = Text {
    ru: "Подтвердите медицинскую справку",
    en: "Confirm the medical certificate",
};

/// Описание задачи на подтверждение справки.
pub const MEDICAL_CERTIFICATE_TASK_DESCRIPTION: Text = Text {
    ru: "Клиент загрузил новую медицинскую справку в кабинете. Откройте карточку клиента, проверьте справку и подтвердите её с датой окончания или отклоните.",
    en: "The client uploaded a new medical certificate in the cabinet. Open the client card, check it and confirm it with an expiry date or reject it.",
};

/// `INVALID_FILE`: файл справки не фото и не PDF или больше 10 МБ.
pub const INVALID_MEDICAL_CERTIFICATE_FILE: Text = Text {
    ru: "Загрузите фото (JPEG, PNG, HEIC) или PDF до 10 МБ",
    en: "Upload a photo (JPEG, PNG, HEIC) or a PDF up to 10 MB",
};

/// `CLIENT_APP_TERMS_REQUIRED`: вход требует принять текущую версию условий — `Messages.ClientAppTermsRequired`.
pub const CLIENT_APP_TERMS_REQUIRED: Text = Text {
    ru: "Примите условия использования, чтобы войти",
    en: "Accept the terms of use to sign in",
};

/// `CLIENT_APP_CODE_WRONG`: неверный код входа — `Messages.ClientAppCodeWrong`.
pub const CLIENT_APP_CODE_WRONG: Text = Text {
    ru: "Неверный код",
    en: "Wrong code",
};

/// `CLIENT_APP_CODE_EXPIRED`: код или звонок больше не действует — `Messages.ClientAppCodeExpired`.
pub const CLIENT_APP_CODE_EXPIRED: Text = Text {
    ru: "Код больше не действует — запросите новый",
    en: "The code is no longer valid — request a new one",
};

/// `CLIENT_APP_CALL_UNAVAILABLE`: вход звонком недоступен — `Messages.ClientAppCallUnavailable`.
pub const CLIENT_APP_CALL_UNAVAILABLE: Text = Text {
    ru: "Вход звонком сейчас недоступен — получите код в Telegram",
    en: "Sign-in by call is unavailable right now — get a code in Telegram",
};

/// `CLIENT_APP_CALL_PENDING`: звонка с номера ещё не было — `Messages.ClientAppCallPending`.
pub const CLIENT_APP_CALL_PENDING: Text = Text {
    ru: "Ждём звонка с вашего номера",
    en: "Waiting for a call from your number",
};

/// `CLIENT_APP_LOGIN_SUSPENDED`: все организации номера в долгу до порога — `Messages.ClientAppLoginSuspended`.
pub const CLIENT_APP_LOGIN_SUSPENDED: Text = Text {
    ru: "Вход временно недоступен — обратитесь в свой клуб",
    en: "Sign-in is temporarily unavailable — contact your club",
};

/// Описание списания за код входа в Telegram в журнале баланса (пишется по-русски) —
/// `Messages.LoginVerificationTelegramCharge`.
pub const LOGIN_VERIFICATION_TELEGRAM_CHARGE: Text = Text {
    ru: "Код входа в кабинет, Telegram",
    en: "Portal sign-in code, Telegram",
};

/// Описание списания за вход звонком в журнале баланса (пишется по-русски) — `Messages.LoginVerificationCallCharge`.
pub const LOGIN_VERIFICATION_CALL_CHARGE: Text = Text {
    ru: "Вход в кабинет, звонок",
    en: "Portal sign-in, call",
};
