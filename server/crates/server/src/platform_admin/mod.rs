//! HTTP API оператора. Маршруты подключаются только к выделенному сокету.

mod audit;
mod operations;

use std::io::ErrorKind;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use anyhow::{Context, ensure};
use api::generated::admin_platform::{AdminPlatformApi, admin_platform_routes};
use api::generated::models::*;
use api::support::{Call, SensitiveRequest};
use athletica_core::clock::Clock;
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, RawUuid, UserId};
use axum::Router;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tokio::net::UnixListener;
use tower_http::catch_panic::CatchPanicLayer;

use self::audit::{Attempt, Target};

/// Зависимости административных обработчиков.
struct Admin {
    db: PgPool,
    clock: Arc<dyn Clock>,
    origin: HeaderValue,
    signing_key: Vec<u8>,
}

/// Прокси подключается к сокету [path] через общий приватный каталог.
pub async fn listener(path: &Path) -> anyhow::Result<UnixListener> {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(meta.file_type().is_socket(), "путь admin занят");
            match tokio::net::UnixStream::connect(path).await {
                Err(error) if error.kind() == ErrorKind::ConnectionRefused => {
                    std::fs::remove_file(path)?;
                }
                Err(error) => return Err(error.into()),
                Ok(_) => anyhow::bail!("admin listener уже запущен"),
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    let listener = UnixListener::bind(path).context("не удалось открыть сокет admin")?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}

/// Роутер для доверенного Unix-сокета. [origin] — настроенный HTTPS origin целиком.
pub fn app(db: PgPool, clock: Arc<dyn Clock>, origin: HeaderValue, signing_key: Vec<u8>) -> Router {
    let state = Arc::new(Admin {
        db,
        clock,
        origin,
        signing_key,
    });
    admin_platform_routes(state.clone())
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(CatchPanicLayer::custom(|_| {
            safe_error(AppError::Internal(anyhow::anyhow!("сбой обработки"))).into_response()
        }))
        .layer(middleware::from_fn_with_state(state, authorize))
}

/// Оператор поступает только от nginx. Для POST требуется тот же origin.
async fn authorize(State(state): State<Arc<Admin>>, mut request: Request, next: Next) -> Response {
    let Some(operator) = request
        .headers()
        .get("x-platform-operator")
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let allowed_origin = request.method() != Method::POST
        || request
            .headers()
            .get_all(header::ORIGIN)
            .iter()
            .eq([&state.origin]);
    request.extensions_mut().insert(SensitiveRequest);
    request.extensions_mut().insert(Operator(operator.clone()));

    let action = if request.method() == Method::POST {
        match request.uri().path() {
            "/api/platform-admin/balance/credit" => Some(AdminAction::Credit),
            "/api/platform-admin/balance/debit" => Some(AdminAction::Debit),
            "/api/platform-admin/organization/seed" => Some(AdminAction::Seed),
            "/api/platform-admin/user/reset-password" => Some(AdminAction::ResetPassword),
            "/api/platform-admin/events/retry" => Some(AdminAction::RetryFailed),
            _ => None,
        }
    } else {
        None
    };
    let Some(action) = action else {
        return if allowed_origin {
            next.run(request).await
        } else {
            StatusCode::FORBIDDEN.into_response()
        };
    };
    let (call, body) = Call::new(request);
    let fallback = Target::from_query(action, &call);
    let attempt = Arc::new(Attempt {
        operator,
        action,
        target: OnceLock::new(),
        reason: OnceLock::new(),
    });
    let mut request = Request::from_parts(call.request, body);
    request.extensions_mut().insert(attempt.clone());

    let response = if allowed_origin {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    };
    if response.status().is_success() {
        return response;
    }

    let reason = match response.status() {
        StatusCode::FORBIDDEN => "ORIGIN_DENIED",
        status if status.is_server_error() => "INTERNAL_ERROR",
        _ => attempt
            .reason
            .get()
            .map_or("INVALID_REQUEST", String::as_str),
    };
    if record_denial(
        &state,
        &attempt,
        attempt.target.get().unwrap_or(&fallback),
        reason,
    )
    .await
    .is_err()
    {
        tracing::error!(?action, "Не удалось записать отказ в журнал платформы");
        return safe_error(AppError::Internal(anyhow::anyhow!("сбой записи журнала")))
            .into_response();
    }
    response
}

/// Проверенный логин для предпросмотра, который не изменяет данные.
#[derive(Clone)]
struct Operator(String);

/// Запись отказа отдельным коммитом после завершения обработчика.
async fn record_denial(
    state: &Admin,
    attempt: &Attempt,
    target: &Target,
    reason: &str,
) -> Result<(), AppError> {
    let mut conn = state.db.acquire().await?;
    audit::write(
        &mut conn,
        attempt,
        target,
        state.clock.now(),
        Some(reason),
        None,
        None,
    )
    .await
}

/// Ошибки инфраструктуры могут содержать значения SQL. Журнал получает только безопасный код.
fn safe_error(error: AppError) -> AppError {
    match error {
        AppError::Internal(_) | AppError::ConstraintViolation { .. } => {
            AppError::Internal(anyhow::anyhow!("ошибка административной операции"))
        }
        error => error,
    }
}

/// Сохраняет код отказа обработчика и очищает ошибки инфраструктуры до формирования ответа.
fn operation_error(call: &Call, error: AppError) -> AppError {
    let error = safe_error(error);
    if let Ok(attempt) = audit::attempt(call) {
        let _ = attempt.reason.set(error.code().to_owned());
    }
    error
}

impl AdminPlatformApi for Admin {
    async fn stats(&self, _: &mut Call) -> Result<AdminStats, AppError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|error| safe_error(error.into()))?;
        read::platform_admin::stats(&mut conn, self.clock.now())
            .await
            .map_err(safe_error)
    }

    async fn organizations(
        &self,
        _: &mut Call,
        q: Option<String>,
        negative: Option<bool>,
    ) -> Result<Vec<AdminOrganization>, AppError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|error| safe_error(error.into()))?;
        read::platform_admin::organizations(&mut conn, q.as_deref(), negative.unwrap_or(false))
            .await
            .map_err(safe_error)
    }

    async fn organization(
        &self,
        _: &mut Call,
        org_id: OrgId,
    ) -> Result<AdminOrganization, AppError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|error| safe_error(error.into()))?;
        read::platform_admin::organization(&mut conn, org_id)
            .await
            .map_err(safe_error)
    }

    async fn audit(
        &self,
        _: &mut Call,
        operator: Option<String>,
        org_id: Option<OrgId>,
        user: Option<String>,
        action: Option<AdminAction>,
        before: Option<RawUuid>,
    ) -> Result<Vec<AdminAuditEntry>, AppError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|error| safe_error(error.into()))?;
        read::platform_admin::audit(
            &mut conn,
            operator.as_deref(),
            org_id,
            user.as_deref(),
            action,
            before,
        )
        .await
        .map_err(safe_error)
    }

    async fn preview_adjustment(
        &self,
        _: &mut Call,
        org_id: OrgId,
        direction: AdminDirection,
        body: AdminAdjustmentInput,
    ) -> Result<AdminAdjustment, AppError> {
        self.preview_balance(org_id, direction, body)
            .await
            .map_err(safe_error)
    }

    async fn credit(
        &self,
        call: &mut Call,
        org_id: OrgId,
        body: AdminAdjustmentConfirmation,
    ) -> Result<AdminAdjustment, AppError> {
        self.adjust(audit::attempt(call)?, org_id, AdminDirection::Credit, body)
            .await
            .map_err(|error| operation_error(call, error))
    }

    async fn debit(
        &self,
        call: &mut Call,
        org_id: OrgId,
        body: AdminAdjustmentConfirmation,
    ) -> Result<AdminAdjustment, AppError> {
        self.adjust(audit::attempt(call)?, org_id, AdminDirection::Debit, body)
            .await
            .map_err(|error| operation_error(call, error))
    }

    async fn seed(
        &self,
        call: &mut Call,
        org_id: OrgId,
        body: AdminSeedInput,
    ) -> Result<AdminSeedResult, AppError> {
        self.fill_demo(audit::attempt(call)?, org_id, body)
            .await
            .map_err(|error| operation_error(call, error))
    }

    async fn user(&self, _: &mut Call, login: String) -> Result<AdminUser, AppError> {
        let mut conn = self
            .db
            .acquire()
            .await
            .map_err(|error| safe_error(error.into()))?;
        read::platform_admin::user(&mut conn, &login)
            .await
            .map_err(safe_error)
    }

    async fn reset_password(
        &self,
        call: &mut Call,
        user_id: UserId,
        login: String,
        body: AdminPasswordInput,
    ) -> Result<(), AppError> {
        self.change_password(audit::attempt(call)?, user_id, &login, body)
            .await
            .map_err(|error| operation_error(call, error))
    }

    async fn preview_retry(
        &self,
        call: &mut Call,
        body: AdminRetryInput,
    ) -> Result<AdminRetryPreview, AppError> {
        let operator = call
            .request
            .extensions
            .get::<Operator>()
            .ok_or(AppError::Unauthorized)?;
        self.preview_failed(&operator.0, body)
            .await
            .map_err(safe_error)
    }

    async fn retry(
        &self,
        call: &mut Call,
        body: AdminRetryConfirmation,
    ) -> Result<AdminRetryResult, AppError> {
        self.retry_failed(audit::attempt(call)?, body)
            .await
            .map_err(|error| operation_error(call, error))
    }
}
