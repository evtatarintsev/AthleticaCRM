//! Тексты уведомлений сотрудникам (`NotificationContent`).

use jiff::civil::Date;

use crate::{Lang, Text, localized_date};

/// `Messages.EmailConfirmedTitle`.
pub const EMAIL_CONFIRMED_TITLE: Text = Text {
    ru: "Email подтверждён",
    en: "Email confirmed",
};

/// `Messages.EmailConfirmedBody`: адрес [email] подтверждён.
pub fn email_confirmed_body(lang: Lang, email: &str) -> String {
    match lang {
        Lang::Ru => format!("Адрес {email} успешно подтверждён."),
        Lang::En => format!("The address {email} has been confirmed."),
    }
}

/// `Messages.GroupScheduleChangedTitle`: изменено расписание группы [group].
pub fn group_schedule_changed_title(lang: Lang, group: &str) -> String {
    match lang {
        Lang::Ru => format!("Изменено расписание группы «{group}»"),
        Lang::En => format!("Schedule changed for group “{group}”"),
    }
}

/// `Messages.GroupScheduleChangedBody`: новое расписание действует с [from], изменил [author].
pub fn group_schedule_changed_body(lang: Lang, from: Date, author: &str) -> String {
    let from = localized_date(from, lang);
    match lang {
        Lang::Ru => format!("Новое расписание действует с {from}. Автор изменения: {author}"),
        Lang::En => format!("The new schedule takes effect on {from}. Changed by {author}"),
    }
}

/// `Messages.MembershipClosePendingTitle`: абонемент [membership] можно закрыть.
pub fn membership_close_pending_title(lang: Lang, membership: &str) -> String {
    match lang {
        Lang::Ru => format!("Абонемент «{membership}» можно закрыть"),
        Lang::En => format!("Membership “{membership}” can be closed"),
    }
}

/// `Messages.MembershipClosePendingBody`.
pub const MEMBERSHIP_CLOSE_PENDING_BODY: Text = Text {
    ru: "Вышел срок или закончились занятия. Закройте абонемент в карточке клиента.",
    en: "The term has ended or no sessions are left. Close the membership on the client card.",
};

/// `Messages.ClientAppLoginSuspendedTitle`.
pub const CLIENT_APP_LOGIN_SUSPENDED_TITLE: Text = Text {
    ru: "Клиенты не могут войти в кабинет",
    en: "Clients cannot sign in to the portal",
};

/// `Messages.ClientAppLoginSuspendedBody`.
pub const CLIENT_APP_LOGIN_SUSPENDED_BODY: Text = Text {
    ru: "Долг организации дошёл до порога. Пополните баланс, чтобы клиенты снова могли входить в кабинет.",
    en: "The organization's debt has reached the limit. Top up the balance so clients can sign in to the portal again.",
};

/// Заголовок уведомления об окончательном отказе бизнес-процесса.
pub const BUSINESS_PROCESS_FAILED_TITLE: Text = Text {
    ru: "Бизнес-процесс завершился с ошибкой",
    en: "Business process failed",
};

/// Текст уведомления с публичным кодом и пользовательским объяснением отказа.
pub fn business_process_failed_body(lang: Lang, error_code: &str, explanation: &str) -> String {
    match lang {
        Lang::Ru => format!("Причина ({error_code}): {explanation}"),
        Lang::En => format!("Reason ({error_code}): {explanation}"),
    }
}

/// Адресат предметного сообщения или отказа недоступен.
pub const BUSINESS_PROCESS_NOTIFICATION_RECIPIENT_UNAVAILABLE: Text = Text {
    ru: "Получатель уведомления недоступен.",
    en: "The notification recipient is unavailable.",
};

/// Указанного запуска нет в организации.
pub const BUSINESS_PROCESS_RUN_NOT_FOUND: Text = Text {
    ru: "Запуск бизнес-процесса не найден.",
    en: "The business process run was not found.",
};
