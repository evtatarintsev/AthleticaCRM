//! Тексты раздела «Организация и сотрудники»: сотрудники, роли, профиль, настройки организации, журнал
//! действий и письмо подтверждения email.

use athletica_core::audit::AuditActionType;

use crate::{Lang, Text};

/// `EmployeesManageDenied` (`requireManageEmployees`).
pub const EMPLOYEES_MANAGE_DENIED: Text = Text {
    ru: "Управлять сотрудниками может только владелец организации",
    en: "Only the organization owner can manage employees",
};

/// `Messages.EmployeeNotFound`.
pub const EMPLOYEE_NOT_FOUND: Text = Text {
    ru: "Сотрудник не найден",
    en: "Employee not found",
};

/// `Messages.EmployeeAlreadyExists`.
pub const EMPLOYEE_ALREADY_EXISTS: Text = Text {
    ru: "Сотрудник с таким идентификатором уже существует",
    en: "Employee with this ID already exists",
};

/// `Messages.EmployeeAccessAlreadySent`.
pub const EMPLOYEE_ACCESS_ALREADY_SENT: Text = Text {
    ru: "Доступ сотруднику уже выдан",
    en: "Employee access has already been granted",
};

/// `Messages.EmployeeIsBlocked`.
pub const EMPLOYEE_IS_BLOCKED: Text = Text {
    ru: "Сотрудник заблокирован: сначала снимите блокировку",
    en: "The employee is blocked: unblock them first",
};

/// `Messages.EmployeeOwnerCannotBeBlocked`.
pub const EMPLOYEE_OWNER_CANNOT_BE_BLOCKED: Text = Text {
    ru: "Владельца организации нельзя заблокировать",
    en: "The organization owner cannot be blocked",
};

/// `Messages.EmployeeCannotBlockSelf`.
pub const EMPLOYEE_CANNOT_BLOCK_SELF: Text = Text {
    ru: "Нельзя заблокировать самого себя",
    en: "You cannot block yourself",
};

/// `Messages.AuthSessionNotFound`.
pub const AUTH_SESSION_NOT_FOUND: Text = Text {
    ru: "Сеанс не найден",
    en: "Session not found",
};

/// `Messages.WrongPassword`.
pub const WRONG_PASSWORD: Text = Text {
    ru: "Неверный текущий пароль",
    en: "Incorrect current password",
};

/// `Messages.OrgNotFound`.
pub const ORG_NOT_FOUND: Text = Text {
    ru: "Организация не найдена",
    en: "Organization not found",
};

/// `Messages.EmailVerificationUnavailable`.
pub const EMAIL_VERIFICATION_UNAVAILABLE: Text = Text {
    ru: "Подтверждение email для этого аккаунта не запрашивалось",
    en: "Email confirmation was not requested for this account",
};

/// `Messages.InvalidEmailConfirmation`.
pub const INVALID_EMAIL_CONFIRMATION: Text = Text {
    ru: "Ссылка недействительна или срок её действия истёк. Войдите в CRM и запросите новое письмо.",
    en: "The link is invalid or expired. Sign in to the CRM and request a new email.",
};

/// `Messages.RegistrationEmailTitle` — тема и заголовок письма подтверждения.
pub const REGISTRATION_EMAIL_TITLE: Text = Text {
    ru: "Добро пожаловать в AthleticaCRM",
    en: "Welcome to AthleticaCRM",
};

/// `Messages.RegistrationEmailBody`.
pub const REGISTRATION_EMAIL_BODY: Text = Text {
    ru: "Спасибо за регистрацию! Подтвердите ваш email. Вы уже можете работать в CRM без ограничений.",
    en: "Thank you for signing up! Please confirm your email. You can already use the CRM without restrictions.",
};

/// `Messages.EmailConfirmationExpiry`.
pub const EMAIL_CONFIRMATION_EXPIRY: Text = Text {
    ru: "Ссылка действует 24 часа. Если кнопка не работает, откройте ссылку ниже.",
    en: "The link expires in 24 hours. If the button does not work, open the link below.",
};

/// `Messages.ConfirmEmailAction`.
pub const CONFIRM_EMAIL_ACTION: Text = Text {
    ru: "Подтвердить email",
    en: "Confirm email",
};

/// `Messages.RegistrationEmailFooter`.
pub const REGISTRATION_EMAIL_FOOTER: Text = Text {
    ru: "Вы получили письмо, потому что этот адрес указан при регистрации в AthleticaCRM. Если это были не вы, просто проигнорируйте письмо.",
    en: "You received this email because this address was used to sign up for AthleticaCRM. If this was not you, simply ignore this email.",
};

/// `Messages.EmailGreeting`: приветствие [name].
pub fn email_greeting(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Ru => format!("Здравствуйте, {name}!"),
        Lang::En => format!("Hello, {name}!"),
    }
}

/// `Messages.MedicalCertificatesHasOpenTasks`: выключить справки нельзя, пока открыто [count] задач.
pub fn medical_certificates_has_open_tasks(lang: Lang, count: i64) -> String {
    match lang {
        Lang::Ru => format!(
            "Нельзя выключить: открытых задач на подтверждение справок — {count}. Завершите их."
        ),
        Lang::En => format!(
            "Cannot turn off: {count} open medical certificate review tasks. Complete them first."
        ),
    }
}

/// `Messages.AuditSubjectUnavailable` — субъект записи журнала уже удалён.
pub const AUDIT_SUBJECT_UNAVAILABLE: Text = Text {
    ru: "Объект больше недоступен",
    en: "Object is no longer available",
};

/// `Messages.AuditLogEntry`: строка журнала «[username]: [details]».
pub fn audit_log_entry(lang: Lang, username: &str, details: &str) -> String {
    match lang {
        Lang::Ru | Lang::En => format!("{username}: {details}"),
    }
}

/// `Messages.auditAction`: действие [action] для строки журнала.
pub fn audit_action(lang: Lang, action: AuditActionType) -> &'static str {
    use AuditActionType as A;
    match lang {
        Lang::Ru => match action {
            A::Create => "создание",
            A::Update => "изменение",
            A::Delete => "удаление",
            A::AuthLogin => "вход в систему",
            A::AuthLogout => "выход из системы",
            A::AuthSignup => "регистрация",
            A::AuthVerifyEmail => "подтверждение email",
            A::MessageSend => "отправка сообщения",
            A::Export => "экспорт данных",
            A::Import => "импорт данных",
            A::AuthChangePassword => "смена пароля",
            A::AuthPasswordReset => "сброс пароля",
            A::BalanceAdjust => "корректировка баланса",
        },
        Lang::En => match action {
            A::Create => "created",
            A::Update => "updated",
            A::Delete => "deleted",
            A::AuthLogin => "signed in",
            A::AuthLogout => "signed out",
            A::AuthSignup => "signed up",
            A::AuthVerifyEmail => "confirmed email",
            A::MessageSend => "sent a message",
            A::Export => "exported data",
            A::Import => "imported data",
            A::AuthChangePassword => "changed password",
            A::AuthPasswordReset => "reset password",
            A::BalanceAdjust => "adjusted balance for",
        },
    }
}

/// `Messages.auditEntity`: тип субъекта [entity_type] в форме для строки журнала.
pub fn audit_entity(lang: Lang, entity_type: Option<&str>) -> &'static str {
    match lang {
        Lang::Ru => match entity_type {
            Some("client") => "клиента",
            Some("client_doc") => "документ клиента",
            Some("group") => "группы",
            Some("employee") => "сотрудника",
            Some("session") => "занятия",
            Some("branch") => "филиала",
            Some("hall") => "зала",
            Some("discipline") => "дисциплины",
            Some("lead_source") => "источника лида",
            Some("custom_field") => "дополнительного поля",
            Some("subscription_tariff") => "тарифа",
            Some("channel_integration") => "канала связи",
            Some("enrollment") => "участия клиента в группе",
            Some("membership") => "абонемента",
            Some("upload") => "файла",
            _ => "объекта",
        },
        Lang::En => match entity_type {
            Some("client") => "client",
            Some("client_doc") => "client document",
            Some("group") => "group",
            Some("employee") => "employee",
            Some("session") => "session",
            Some("branch") => "branch",
            Some("hall") => "hall",
            Some("discipline") => "discipline",
            Some("lead_source") => "lead source",
            Some("custom_field") => "custom field",
            Some("subscription_tariff") => "subscription tariff",
            Some("channel_integration") => "channel integration",
            Some("enrollment") => "client enrollment",
            Some("membership") => "membership",
            Some("upload") => "file",
            _ => "object",
        },
    }
}
