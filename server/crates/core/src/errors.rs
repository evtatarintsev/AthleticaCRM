//! Ошибки приложения и их HTTP-ответы — аналог `AppError`/`DomainError`, `StatusPages` и `storage/DbError.kt`
//! (design.md, D5).
//!
//! Ответы 1:1 с Kotlin: бизнес-ошибка — 400 `ErrorResponse(code, message)`; негодное значение для БД —
//! 400 `INVALID_VALUE`; неразбираемый запрос — 400 `INVALID_REQUEST`; неизвестный путь — 404 `NOT_FOUND`;
//! отказ аутентификации, блокировка и отзыв сессии — 401 с телом-текстом; прочее — 500 `INTERNAL_ERROR`.

use axum::extract::multipart::{MultipartError, MultipartRejection};
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

/// Тело 401: Kotlin отвечает строкой, а не `ErrorResponse`.
pub const UNAUTHORIZED_BODY: &str = "Token expired or invalid";

/// SQLSTATE класса 22, означающие негодное входное значение (`INPUT_DATA_EXCEPTIONS` в `DbError.kt`).
/// Прочие ошибки данных (деление на ноль, неизвестный пояс в `AT TIME ZONE`) — ошибка запроса, HTTP 500.
const INPUT_DATA_EXCEPTIONS: [&str; 9] = [
    "22001", "22003", "22007", "22008", "22021", "22P02", "22P05", "2201W", "2201X",
];

/// Ошибка приложения; HTTP-ответ на неё даёт только [`IntoResponse`] этого типа.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Бизнес-ошибка: правило предметной области или некорректные данные; [`AppError::code`] и
    /// сообщение уходят клиенту, поэтому сообщение локализуется и не содержит технических деталей.
    #[error("{code}: {message}")]
    Domain {
        /// Машиночитаемый код ошибки.
        code: String,
        /// Описание ошибки для пользователя.
        message: String,
    },
    /// Ошибки схемы процесса с адресами исправления.
    #[error("{code}: {message}")]
    BusinessProcessValidation {
        /// Код первой проблемы для прежних клиентов.
        code: String,
        /// Локализованное описание первой проблемы.
        message: String,
        /// Типизированные проблемы, сериализованные на границе предметной области.
        issues: serde_json::Value,
    },
    /// Значение, которое PostgreSQL отверг как данные (SQLSTATE из списка класса 22); текст драйвера — только в лог.
    #[error("INVALID_VALUE: {0}")]
    InvalidValue(String),
    /// Тело, query или multipart не разобраны (отказ экстрактора axum); подробность — только в лог.
    #[error("INVALID_REQUEST: {0}")]
    InvalidRequest(String),
    /// Неизвестный путь (fallback роутера).
    #[error("NOT_FOUND")]
    NotFound,
    /// Токен отсутствует, недействителен или истёк.
    #[error("UNAUTHORIZED")]
    Unauthorized,
    /// Запрос заблокированного сотрудника: ответ как при недействительном токене.
    #[error("EMPLOYEE_BLOCKED: Employee is blocked")]
    EmployeeBlocked,
    /// Сессия токена завершена или не существует: ответ как при недействительном токене.
    #[error("SESSION_REVOKED: Session is revoked")]
    SessionRevoked,
    /// Нарушение ограничения целостности, не переведённое в бизнес-ошибку через [`OnViolation::on_violation`].
    #[error("CONSTRAINT_VIOLATION {constraint:?}: {message}")]
    ConstraintViolation {
        /// Имя ограничения; `None`, если PostgreSQL его не сообщил.
        constraint: Option<String>,
        /// Текст ошибки драйвера, только для лога.
        message: String,
    },
    /// Сбой сервера: в ответе только `INTERNAL_ERROR`, подробности — в лог.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    /// Бизнес-ошибка с кодом [code] и сообщением [message] — аналог `CommonDomainError`.
    pub fn domain(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Domain {
            code: code.into(),
            message: message.into(),
        }
    }

    /// Машиночитаемый код ошибки, как у Kotlin `AppError.code`.
    pub fn code(&self) -> &str {
        match self {
            Self::Domain { code, .. } | Self::BusinessProcessValidation { code, .. } => code,
            Self::InvalidValue(_) => "INVALID_VALUE",
            Self::InvalidRequest(_) => "INVALID_REQUEST",
            Self::NotFound => "NOT_FOUND",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::EmployeeBlocked => "EMPLOYEE_BLOCKED",
            Self::SessionRevoked => "SESSION_REVOKED",
            Self::ConstraintViolation { .. } => "CONSTRAINT_VIOLATION",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

/// JSON-ответ со схемой `ErrorResponse` спеки (`core` не зависит от `api`) и статусом [status]. `fields: null`
/// пишется явно, как у Kotlin (`encodeDefaults`): контракты веб-клиентов требуют поле.
fn error_response(status: StatusCode, code: &str, message: &str) -> Response {
    let body = serde_json::json!({ "code": code, "message": message, "fields": null }).to_string();
    (status, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthorized | Self::EmployeeBlocked | Self::SessionRevoked => {
                (StatusCode::UNAUTHORIZED, UNAUTHORIZED_BODY).into_response()
            }
            Self::Domain { code, message } => {
                error_response(StatusCode::BAD_REQUEST, &code, &message)
            }
            Self::BusinessProcessValidation { code, message, issues } => (
                StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({ "code": code, "message": message, "fields": null, "issues": issues })),
            ).into_response(),
            Self::InvalidValue(detail) => {
                tracing::warn!("Rejected value: {detail}");
                error_response(StatusCode::BAD_REQUEST, "INVALID_VALUE", "Invalid value")
            }
            Self::InvalidRequest(detail) => {
                tracing::debug!("Invalid request: {detail}");
                error_response(
                    StatusCode::BAD_REQUEST,
                    "INVALID_REQUEST",
                    "Invalid request",
                )
            }
            Self::NotFound => {
                error_response(StatusCode::NOT_FOUND, "NOT_FOUND", "Resource not found")
            }
            err @ (Self::ConstraintViolation { .. } | Self::Internal(_)) => {
                tracing::error!("Unhandled error: {err:?}");
                error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "Something went wrong",
                )
            }
        }
    }
}

impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<QueryRejection> for AppError {
    fn from(rejection: QueryRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<PathRejection> for AppError {
    fn from(rejection: PathRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<MultipartRejection> for AppError {
    fn from(rejection: MultipartRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<MultipartError> for AppError {
    fn from(err: MultipartError) -> Self {
        Self::InvalidRequest(err.body_text())
    }
}

impl From<sqlx::Error> for AppError {
    /// Перевод ошибки sqlx на границе хранилища: класс 23 — [`AppError::ConstraintViolation`],
    /// SQLSTATE из [`INPUT_DATA_EXCEPTIONS`] — [`AppError::InvalidValue`], прочее — [`AppError::Internal`].
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &err {
            let code = db.code();
            let code = code.as_deref().unwrap_or_default();
            if code.starts_with("23") {
                return Self::ConstraintViolation {
                    constraint: db.constraint().map(str::to_owned),
                    message: db.message().to_owned(),
                };
            }
            if INPUT_DATA_EXCEPTIONS.contains(&code) {
                return Self::InvalidValue(db.message().to_owned());
            }
        }
        Self::Internal(err.into())
    }
}

/// Перевод ожидаемого нарушения ограничения в бизнес-ошибку по имени ограничения — аналог `.onViolation`.
pub trait OnViolation<T> {
    /// Заменяет [`AppError::ConstraintViolation`] ограничения [constraint] ошибкой из [error];
    /// остальные ошибки проходят как есть.
    fn on_violation(
        self,
        constraint: &str,
        error: impl FnOnce() -> AppError,
    ) -> Result<T, AppError>;
}

impl<T, E: Into<AppError>> OnViolation<T> for Result<T, E> {
    fn on_violation(
        self,
        constraint: &str,
        error: impl FnOnce() -> AppError,
    ) -> Result<T, AppError> {
        self.map_err(|err| match err.into() {
            AppError::ConstraintViolation {
                constraint: Some(name),
                ..
            } if name == constraint => error(),
            other => other,
        })
    }
}

/// Возвращает из функции ошибку, если условие ложно — аналог Kotlin `ensure`.
///
/// `ensure!(cond, "CODE", "сообщение")` — бизнес-ошибка [`AppError::domain`];
/// `ensure!(cond, error)` — любая ошибка, приводимая к ошибке функции через `From`.
#[macro_export]
macro_rules! ensure {
    ($cond:expr, $code:expr, $message:expr $(,)?) => {
        if !$cond {
            return ::core::result::Result::Err(
                $crate::errors::AppError::domain($code, $message).into(),
            );
        }
    };
    ($cond:expr, $error:expr $(,)?) => {
        if !$cond {
            return ::core::result::Result::Err($error.into());
        }
    };
}

/// Значение из `Option` или возврат ошибки из функции — аналог Kotlin `ensureNotNull`.
///
/// `ensure_some!(opt, "CODE", "сообщение")` или `ensure_some!(opt, error)`, как у [`ensure!`].
#[macro_export]
macro_rules! ensure_some {
    ($option:expr, $code:expr, $message:expr $(,)?) => {
        match $option {
            ::core::option::Option::Some(value) => value,
            ::core::option::Option::None => {
                return ::core::result::Result::Err(
                    $crate::errors::AppError::domain($code, $message).into(),
                );
            }
        }
    };
    ($option:expr, $error:expr $(,)?) => {
        match $option {
            ::core::option::Option::Some(value) => value,
            ::core::option::Option::None => return ::core::result::Result::Err($error.into()),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;
    use std::error::Error as StdError;
    use std::fmt;

    /// Статус, тип содержимого и тело ответа на ошибку.
    async fn response(err: AppError) -> (StatusCode, String, String) {
        let response = err.into_response();
        let status = response.status();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap().to_owned())
            .unwrap_or_default();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            content_type,
            String::from_utf8(body.to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn domain_error_is_400_with_code_and_message() {
        let (status, content_type, body) =
            response(AppError::domain("GROUP_NOT_FOUND", "Группа не найдена")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(content_type, "application/json");
        assert_eq!(
            body,
            r#"{"code":"GROUP_NOT_FOUND","message":"Группа не найдена","fields":null}"#
        );
    }

    #[tokio::test]
    async fn invalid_value_is_400_without_driver_text() {
        let (status, _, body) =
            response(AppError::InvalidValue("value too long for type".into())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            r#"{"code":"INVALID_VALUE","message":"Invalid value","fields":null}"#
        );
    }

    #[tokio::test]
    async fn invalid_request_is_400() {
        let (status, _, body) = response(AppError::InvalidRequest("EOF".into())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            r#"{"code":"INVALID_REQUEST","message":"Invalid request","fields":null}"#
        );
    }

    #[tokio::test]
    async fn not_found_is_404() {
        let (status, _, body) = response(AppError::NotFound).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            body,
            r#"{"code":"NOT_FOUND","message":"Resource not found","fields":null}"#
        );
    }

    #[tokio::test]
    async fn auth_failures_are_401_with_text_body() {
        for err in [
            AppError::Unauthorized,
            AppError::EmployeeBlocked,
            AppError::SessionRevoked,
        ] {
            let (status, content_type, body) = response(err).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED);
            assert!(content_type.starts_with("text/plain"), "{content_type}");
            assert_eq!(body, "Token expired or invalid");
        }
    }

    #[tokio::test]
    async fn internal_and_unmapped_violation_are_500_without_details() {
        let violation = AppError::ConstraintViolation {
            constraint: Some("uq_groups_org_name".into()),
            message: "duplicate key".into(),
        };
        for err in [
            AppError::Internal(anyhow::anyhow!("connection refused")),
            violation,
        ] {
            let (status, _, body) = response(err).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
            assert_eq!(
                body,
                r#"{"code":"INTERNAL_ERROR","message":"Something went wrong","fields":null}"#
            );
        }
    }

    /// Ошибка базы с заданными SQLSTATE и ограничением — подмена ответа PostgreSQL.
    #[derive(Debug)]
    struct FakeDbError {
        code: &'static str,
        constraint: Option<&'static str>,
    }

    impl fmt::Display for FakeDbError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "db error {}", self.code)
        }
    }

    impl StdError for FakeDbError {}

    impl sqlx::error::DatabaseError for FakeDbError {
        fn message(&self) -> &str {
            "db error"
        }

        fn code(&self) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.code))
        }

        fn constraint(&self) -> Option<&str> {
            self.constraint
        }

        fn as_error(&self) -> &(dyn StdError + Send + Sync + 'static) {
            self
        }

        fn as_error_mut(&mut self) -> &mut (dyn StdError + Send + Sync + 'static) {
            self
        }

        fn into_error(self: Box<Self>) -> Box<dyn StdError + Send + Sync + 'static> {
            self
        }

        fn kind(&self) -> sqlx::error::ErrorKind {
            sqlx::error::ErrorKind::Other
        }
    }

    fn db_error(code: &'static str, constraint: Option<&'static str>) -> sqlx::Error {
        sqlx::Error::Database(Box::new(FakeDbError { code, constraint }))
    }

    #[test]
    fn integrity_violation_carries_constraint_name() {
        let err = AppError::from(db_error("23505", Some("uq_groups_org_name")));
        assert!(matches!(
            err,
            AppError::ConstraintViolation { constraint: Some(ref name), .. } if name == "uq_groups_org_name"
        ));
    }

    #[test]
    fn input_data_exceptions_are_invalid_value() {
        INPUT_DATA_EXCEPTIONS.iter().for_each(|code| {
            assert_eq!(
                AppError::from(db_error(code, None)).code(),
                "INVALID_VALUE",
                "{code}"
            );
        });
    }

    #[test]
    fn other_data_exceptions_and_driver_errors_are_internal() {
        assert_eq!(
            AppError::from(db_error("22012", None)).code(),
            "INTERNAL_ERROR"
        );
        assert_eq!(
            AppError::from(db_error("42601", None)).code(),
            "INTERNAL_ERROR"
        );
        assert_eq!(
            AppError::from(sqlx::Error::RowNotFound).code(),
            "INTERNAL_ERROR"
        );
    }

    #[test]
    fn on_violation_maps_only_named_constraint() {
        let named: Result<(), sqlx::Error> = Err(db_error("23505", Some("uq_groups_org_name")));
        let mapped = named.on_violation("uq_groups_org_name", || {
            AppError::domain("GROUP_EXISTS", "Группа уже есть")
        });
        assert_eq!(mapped.unwrap_err().code(), "GROUP_EXISTS");

        let other: Result<(), sqlx::Error> = Err(db_error("23503", Some("fk_groups_org")));
        let kept = other.on_violation("uq_groups_org_name", || {
            AppError::domain("GROUP_EXISTS", "Группа уже есть")
        });
        assert_eq!(kept.unwrap_err().code(), "CONSTRAINT_VIOLATION");
    }

    fn positive(value: i32) -> Result<i32, AppError> {
        ensure!(
            value > 0,
            "POSITIVE_VALUE_REQUIRED",
            "Значение должно быть положительным"
        );
        Ok(value)
    }

    fn first(values: &[i32]) -> Result<i32, AppError> {
        let value = ensure_some!(values.first(), AppError::NotFound);
        Ok(*value)
    }

    #[test]
    fn ensure_returns_domain_error_when_condition_fails() {
        assert_eq!(positive(1).unwrap(), 1);
        assert_eq!(positive(0).unwrap_err().code(), "POSITIVE_VALUE_REQUIRED");
    }

    #[test]
    fn ensure_some_unwraps_or_returns_error() {
        assert_eq!(first(&[3]).unwrap(), 3);
        assert_eq!(first(&[]).unwrap_err().code(), "NOT_FOUND");
    }
}
