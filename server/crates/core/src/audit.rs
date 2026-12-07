//! Типы действий журнала аудита — аналог `core/audit/AuditActionType.kt`.

/// Действие, записанное в журнал аудита; в БД — [`AuditActionType::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuditActionType {
    /// Создание сущности.
    Create,
    /// Изменение сущности (Kotlin пишет его и при первом сохранении справочников).
    Update,
    /// Удаление сущности.
    Delete,
    /// Вход в систему.
    AuthLogin,
    /// Выход из системы.
    AuthLogout,
    /// Регистрация организации.
    AuthSignup,
    /// Подтверждение email.
    AuthVerifyEmail,
    /// Отправка сообщения.
    MessageSend,
    /// Экспорт данных.
    Export,
    /// Импорт данных.
    Import,
    /// Смена пароля.
    AuthChangePassword,
    /// Сброс пароля.
    AuthPasswordReset,
    /// Корректировка баланса.
    BalanceAdjust,
}

impl AuditActionType {
    /// Все типы в порядке `AuditActionType.entries` Kotlin.
    pub const ALL: [AuditActionType; 13] = [
        Self::Create,
        Self::Update,
        Self::Delete,
        Self::AuthLogin,
        Self::AuthLogout,
        Self::AuthSignup,
        Self::AuthVerifyEmail,
        Self::MessageSend,
        Self::Export,
        Self::Import,
        Self::AuthChangePassword,
        Self::AuthPasswordReset,
        Self::BalanceAdjust,
    ];

    /// Значение колонки `audit_logs.action_type`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
            Self::AuthLogin => "auth_login",
            Self::AuthLogout => "auth_logout",
            Self::AuthSignup => "auth_signup",
            Self::AuthVerifyEmail => "auth_verify_email",
            Self::MessageSend => "message_send",
            Self::Export => "export",
            Self::Import => "import",
            Self::AuthChangePassword => "auth_change_password",
            Self::AuthPasswordReset => "auth_password_reset",
            Self::BalanceAdjust => "balance_adjust",
        }
    }

    /// Тип по коду [code]; неизвестный код — `None`.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.code() == code)
    }
}
