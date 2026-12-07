//! Тексты входа, регистрации, сброса пароля и стартовых справочников новой организации.

use crate::Text;

/// `Messages.InvalidRegistrationEmail`.
pub const INVALID_REGISTRATION_EMAIL: Text = Text {
    ru: "Укажите корректный email",
    en: "Enter a valid email",
};

/// `Messages.LoginTemporarilyLocked`.
pub const LOGIN_TEMPORARILY_LOCKED: Text = Text {
    ru: "Слишком много неверных попыток входа. Попробуйте через 15 минут или восстановите пароль",
    en: "Too many failed sign-in attempts. Try again in 15 minutes or reset your password",
};

/// `Messages.DemoOrgNotEmpty`.
pub const DEMO_ORG_NOT_EMPTY: Text = Text {
    ru: "Организация уже заполнена (клиенты, группы, дисциплины, тарифы, кассы, поля, филиалы или залы) — наполнить можно только новую организацию",
    en: "The organization already has data (clients, groups, disciplines, tariffs, cash accounts, fields, branches or halls) — only a new organization can be filled",
};

/// `Messages.DemoOwnerNotFound`.
pub const DEMO_OWNER_NOT_FOUND: Text = Text {
    ru: "У организации нет владельца с учётной записью",
    en: "The organization has no owner with an account",
};

/// `Messages.InvalidPasswordReset`.
pub const INVALID_PASSWORD_RESET: Text = Text {
    ru: "Ссылка недействительна или срок её действия истёк. Запросите новое письмо для сброса пароля.",
    en: "The link is invalid or expired. Request a new password reset email.",
};

/// `Messages.EmptyNewPassword`.
pub const EMPTY_NEW_PASSWORD: Text = Text {
    ru: "Введите новый пароль",
    en: "Enter a new password",
};

/// `Messages.CannotTerminateCurrentSession`.
pub const CANNOT_TERMINATE_CURRENT_SESSION: Text = Text {
    ru: "Текущий сеанс завершается выходом",
    en: "Use sign out to end the current session",
};

/// `Messages.PasswordResetEmailTitle`.
pub const PASSWORD_RESET_EMAIL_TITLE: Text = Text {
    ru: "Сброс пароля AthleticaCRM",
    en: "AthleticaCRM password reset",
};

/// `Messages.PasswordResetEmailBody`.
pub const PASSWORD_RESET_EMAIL_BODY: Text = Text {
    ru: "Мы получили запрос на сброс пароля вашего аккаунта. Чтобы задать новый пароль, нажмите кнопку ниже. После сброса все открытые сеансы будут завершены.",
    en: "We received a request to reset the password for your account. To set a new password, press the button below. All open sessions will be signed out after the reset.",
};

/// `Messages.PasswordResetExpiry`.
pub const PASSWORD_RESET_EXPIRY: Text = Text {
    ru: "Ссылка действует 1 час и сработает один раз. Если кнопка не работает, откройте ссылку ниже.",
    en: "The link expires in 1 hour and works once. If the button does not work, open the link below.",
};

/// `Messages.PasswordResetAction`.
pub const PASSWORD_RESET_ACTION: Text = Text {
    ru: "Задать новый пароль",
    en: "Set a new password",
};

/// `Messages.PasswordResetEmailFooter`.
pub const PASSWORD_RESET_EMAIL_FOOTER: Text = Text {
    ru: "Вы получили письмо, потому что для этого адреса запросили сброс пароля в AthleticaCRM. Если это были не вы, просто проигнорируйте письмо — пароль не изменится.",
    en: "You received this email because a password reset was requested for this address in AthleticaCRM. If this was not you, simply ignore this email: your password will not change.",
};

/// `Messages.DefaultBranchName`.
pub const DEFAULT_BRANCH_NAME: Text = Text {
    ru: "Основной",
    en: "Main",
};

/// `Messages.DefaultHallName`.
pub const DEFAULT_HALL_NAME: Text = Text {
    ru: "Основной",
    en: "Main",
};

/// Предустановленные метки посещаемости по порядку справочника и признак «присутствовал» —
/// `DefaultAttendanceLabels`.
pub const DEFAULT_ATTENDANCE_LABELS: [(Text, bool); 5] = [
    (
        Text {
            ru: "Опоздал",
            en: "Late",
        },
        true,
    ),
    (
        Text {
            ru: "Ушёл раньше",
            en: "Left early",
        },
        true,
    ),
    (
        Text {
            ru: "Болеет",
            en: "Sick",
        },
        false,
    ),
    (
        Text {
            ru: "Предупредил",
            en: "Excused",
        },
        false,
    ),
    (
        Text {
            ru: "Прогул",
            en: "Truant",
        },
        false,
    ),
];

/// Стартовые источники клиентов: название и пояснение — `DefaultLeadSources`.
pub const DEFAULT_LEAD_SOURCES: [(Text, Text); 10] = [
    (
        Text {
            ru: "Рекомендация",
            en: "Referral",
        },
        Text {
            ru: "Посоветовали друзья, знакомые или действующие клиенты",
            en: "Recommended by friends, acquaintances or current clients",
        },
    ),
    (
        Text {
            ru: "Соцсети",
            en: "Social media",
        },
        Text {
            ru: "Публикации и страницы в соцсетях, кроме платной рекламы",
            en: "Posts and pages on social networks, excluding paid ads",
        },
    ),
    (
        Text {
            ru: "Таргетированная реклама",
            en: "Paid social ads",
        },
        Text {
            ru: "Платная реклама в соцсетях",
            en: "Paid advertising on social networks",
        },
    ),
    (
        Text {
            ru: "Поиск в интернете",
            en: "Web search",
        },
        Text {
            ru: "Поисковые системы, включая контекстную рекламу",
            en: "Search engines, including search ads",
        },
    ),
    (
        Text {
            ru: "Карты и отзывы",
            en: "Maps & reviews",
        },
        Text {
            ru: "Карточка организации на картах и в сервисах отзывов",
            en: "Business listing on maps and review services",
        },
    ),
    (
        Text {
            ru: "Сайт",
            en: "Website",
        },
        Text {
            ru: "Пришёл напрямую через сайт организации",
            en: "Came directly through the organization's website",
        },
    ),
    (
        Text {
            ru: "Вывеска / проходил мимо",
            en: "Walk-in / signage",
        },
        Text {
            ru: "Увидел зал, вывеску или листовку поблизости",
            en: "Saw the venue, a sign or a flyer nearby",
        },
    ),
    (
        Text {
            ru: "Мероприятие",
            en: "Event",
        },
        Text {
            ru: "Соревнования, открытая тренировка, день открытых дверей, выступление",
            en: "Competition, open class, open day or performance",
        },
    ),
    (
        Text {
            ru: "Школа / детский сад",
            en: "School / kindergarten",
        },
        Text {
            ru: "Презентации и объявления в школах и детских садах",
            en: "Presentations and announcements at schools and kindergartens",
        },
    ),
    (
        Text {
            ru: "Другое",
            en: "Other",
        },
        Text {
            ru: "Всё, что не подходит под остальные источники",
            en: "Anything that does not fit the other sources",
        },
    ),
];

/// Начальные статьи ДДС: название, доход ли это, системный код — `SEED_ARTICLES` (`seedCashArticles`).
pub const SEED_CASH_ARTICLES: [(Text, bool, Option<&str>); 10] = [
    (
        Text {
            ru: "Поступления от клиентов",
            en: "Client receipts",
        },
        true,
        Some("client_receipts"),
    ),
    (
        Text {
            ru: "Возвраты клиентам",
            en: "Client refunds",
        },
        false,
        Some("client_refunds"),
    ),
    (
        Text {
            ru: "Прочие доходы",
            en: "Other income",
        },
        true,
        None,
    ),
    (
        Text {
            ru: "Аренда",
            en: "Rent",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Зарплата",
            en: "Payroll",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Налоги",
            en: "Taxes",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Реклама",
            en: "Advertising",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Инвентарь",
            en: "Equipment",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Комиссия эквайринга",
            en: "Acquiring fees",
        },
        false,
        None,
    ),
    (
        Text {
            ru: "Прочие расходы",
            en: "Other expenses",
        },
        false,
        None,
    ),
];
