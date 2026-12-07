//! Реализация `AuthApi` — аналог `routes/AuthRoutes.kt`: вход, регистрация, обновление токенов, подтверждение
//! почты и сброс пароля — без токена; выход, сеансы пользователя, его филиалы и смена филиала — под токеном
//! сотрудника. Выпущенные токены уходят и в cookie (с `Secure` вне режима разработки), и в тело ответа. Сроки
//! токенов, сессий, блокировки входа и ссылок из писем — системное время ([`system_now`]), как у Kotlin.

use std::sync::Arc;

use api::generated::auth::{AuthApi, auth_routes};
use api::generated::models::{
    AuthBranchesRequest, AuthBranchesResponse, ConfirmEmailRequest, ConfirmEmailResponse,
    EmailConfirmationStatus, ForgotPasswordRequest, LoginRequest, LoginResponse,
    ResetPasswordRequest, SessionListResponse, SignUpRequest, SwitchBranchRequest,
    TerminateSessionRequest,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{AuthSessionId, BranchId, UserId};
use axum::Router;
use axum::http::header::{SET_COOKIE, USER_AGENT};
use axum::http::{HeaderMap, HeaderValue};
use domain::audit::{self, AuditAction};
use domain::auth::email_verifications::{self, ConfirmResult};
use domain::auth::sessions::{self, IssuedSession};
use domain::auth::sign_up::{SignUp, sign_up};
use domain::auth::{self as auth_domain, AuthUser, password_resets};
use i18n::auth::CANNOT_TERMINATE_CURRENT_SESSION;
use serde_json::Value;
use uuid::Uuid;

use super::jwt::{
    CLAIM_SESSION_ID, CLAIM_TYPE, EMPLOYEE_COOKIE, EMPLOYEE_REFRESH_COOKIE, TYPE_REFRESH,
};
use super::{
    ACCESS_TOKEN_TTL, REFRESH_TOKEN_TTL, bootstrap_ctx, client_ip, jwt, kotlin_uuid, system_now,
    uuid_claim,
};
use crate::lang::lang_from_headers;
use crate::state::AppState;

/// Путь, на который браузер отправляет cookie с refresh токеном.
const REFRESH_TOKEN_COOKIE_PATH: &str = "/api/auth/refresh-token";

/// Маршруты `AuthApi` над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    auth_routes(state.clone(), state.clone())
}

impl AuthApi for AppState {
    async fn branches(
        &self,
        call: &mut Call,
        body: AuthBranchesRequest,
    ) -> Result<AuthBranchesResponse, AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let result = async {
            let mut tx = self.db.begin().await?;
            let not_selected = BranchId(Uuid::nil());
            let user = auth_domain::verify_credentials(
                &mut tx,
                &body.username,
                &body.password,
                not_selected,
                lang,
                system_now(),
            )
            .await?;
            let ctx = bootstrap_ctx(&mut tx, &user, lang, client_ip(&call.request)).await?;
            let branches = read::refdata::branches(&ctx, &mut tx).await?.branches;
            tx.commit().await?;
            Ok(AuthBranchesResponse { branches })
        }
        .await;
        self.counting_failures(&body.username, result).await
    }

    async fn confirm_email(
        &self,
        call: &mut Call,
        body: ConfirmEmailRequest,
    ) -> Result<ConfirmEmailResponse, AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let ip = client_ip(&call.request);
        let mut tx = self.db.begin().await?;
        let result = email_verifications::confirm(
            &mut tx,
            &body.token,
            lang,
            ip.as_deref(),
            system_now(),
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(ConfirmEmailResponse {
            status: match result {
                ConfirmResult::Confirmed => EmailConfirmationStatus::Confirmed,
                ConfirmResult::AlreadyConfirmed => EmailConfirmationStatus::AlreadyConfirmed,
            },
        })
    }

    async fn forgot_password(
        &self,
        call: &mut Call,
        body: ForgotPasswordRequest,
    ) -> Result<(), AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let mut tx = self.db.begin().await?;
        password_resets::request(
            &mut tx,
            &body.email,
            lang,
            system_now(),
            &self.crm_public_url,
        )
        .await?;
        Ok(tx.commit().await?)
    }

    async fn login(&self, call: &mut Call, body: LoginRequest) -> Result<LoginResponse, AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let ip = client_ip(&call.request);
        let result = async {
            let mut tx = self.db.begin().await?;
            let now = system_now();
            let user = auth_domain::verify_credentials(
                &mut tx,
                &body.username,
                &body.password,
                body.branch_id,
                lang,
                now,
            )
            .await?;
            let ctx = bootstrap_ctx(&mut tx, &user, lang, ip.clone()).await?;
            ensure_branch_available(&ctx, &mut tx, body.branch_id).await?;
            auth_domain::audit(
                &mut tx,
                user.org_id,
                user.id,
                &user.username,
                AuditAction::AuthLogin,
                ip.as_deref(),
                None,
            )
            .await?;
            let session = new_session(&mut tx, &call.request.headers, &user, ip.as_deref()).await?;
            tx.commit().await?;
            Ok((user, session))
        }
        .await;
        let (user, session) = self.counting_failures(&body.username, result).await?;
        self.tokens(call, &user, &session)
    }

    async fn logout(&self, call: &mut Call, ctx: EmployeeCtx) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        if let Some(session_id) = ctx.session_id {
            sessions::delete(&mut tx, session_id, ctx.user_id, ctx.lang).await?;
        }
        audit::log_action(&ctx, &mut tx, AuditAction::AuthLogout).await?;
        tx.commit().await?;
        let secure = self.secure_cookies;
        set_cookie(call, EMPLOYEE_COOKIE, "", 0, "/", secure)?;
        set_cookie(
            call,
            EMPLOYEE_REFRESH_COOKIE,
            "",
            0,
            REFRESH_TOKEN_COOKIE_PATH,
            secure,
        )
    }

    async fn my_branches(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<AuthBranchesResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let branches = read::refdata::branches(&ctx, &mut conn).await?.branches;
        Ok(AuthBranchesResponse { branches })
    }

    async fn refresh_token(&self, call: &mut Call) -> Result<LoginResponse, AppError> {
        let invalid = || {
            AppError::domain(
                "INVALID_REFRESH_TOKEN",
                "Refresh token is missing or invalid",
            )
        };
        let revoked = || AppError::domain("SESSION_REVOKED", "Session is revoked");
        let token = refresh_token(&call.request.headers).ok_or_else(invalid)?;
        let claims = self.jwt.refresh_claims(&token).ok_or_else(invalid)?;
        athletica_core::ensure!(
            claims.get(CLAIM_TYPE).and_then(Value::as_str) == Some(TYPE_REFRESH),
            invalid()
        );
        let user_id = UserId(uuid_claim(&claims, "userId")?);
        let branch_id = BranchId(uuid_claim(&claims, "branchId")?);
        let uuid = |name: &str| {
            claims
                .get(name)
                .and_then(Value::as_str)
                .and_then(kotlin_uuid)
        };
        let (Some(session_id), Some(jti)) = (uuid(CLAIM_SESSION_ID), uuid("jti")) else {
            return Err(revoked());
        };
        let ip = client_ip(&call.request);
        let mut tx = self.db.begin().await?;
        let rotated = sessions::rotate(
            &mut tx,
            AuthSessionId(session_id),
            jti,
            ip.as_deref(),
            system_now(),
        )
        .await?;
        let Some(session) = rotated else {
            // устаревший токен удалил сессию: удаление фиксируется, ответ — ошибка
            tx.commit().await?;
            return Err(revoked());
        };
        let user = auth_domain::user_by_id(&mut tx, user_id, branch_id).await?;
        tx.commit().await?;
        self.tokens(call, &user, &session)
    }

    async fn reset_password(
        &self,
        call: &mut Call,
        body: ResetPasswordRequest,
    ) -> Result<(), AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let ip = client_ip(&call.request);
        let mut tx = self.db.begin().await?;
        password_resets::reset(
            &mut tx,
            &body.token,
            &body.new_password,
            lang,
            ip.as_deref(),
            system_now(),
            self.clock.now(),
        )
        .await?;
        Ok(tx.commit().await?)
    }

    async fn sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<SessionListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let since = system_now() - REFRESH_TOKEN_TTL;
        read::employees::sessions(&ctx, &mut conn, ctx.employee.id, since).await
    }

    async fn sessions_terminate(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: TerminateSessionRequest,
    ) -> Result<(), AppError> {
        athletica_core::ensure!(
            ctx.session_id != Some(body.session_id),
            "CANNOT_TERMINATE_CURRENT_SESSION",
            CANNOT_TERMINATE_CURRENT_SESSION.get(ctx.lang)
        );
        let mut tx = self.db.begin().await?;
        sessions::delete(&mut tx, body.session_id, ctx.user_id, ctx.lang).await?;
        Ok(tx.commit().await?)
    }

    async fn sessions_terminate_others(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        sessions::delete_others(&mut tx, ctx.user_id, ctx.session_id).await?;
        Ok(tx.commit().await?)
    }

    async fn sign_up(
        &self,
        call: &mut Call,
        body: SignUpRequest,
    ) -> Result<LoginResponse, AppError> {
        // shortcut: наполнение демо-организации (`DemoAuth`, `DemoData`) переносит 14.2; до него демо-экземпляр
        // регистрирует через Kotlin, а Rust отказывает до записи, чтобы не создать пустую «демо»-организацию
        if self.demo {
            return Err(
                anyhow::anyhow!("демо-регистрация ещё не перенесена в Rust (задача 14.2)").into(),
            );
        }
        let lang = lang_from_headers(&call.request.headers);
        let ip = client_ip(&call.request);
        let request = SignUp {
            company_name: body.company_name,
            user_name: body.user_name,
            login: body.login,
            password: body.password,
            timezone: body.timezone.as_str().to_owned(),
            currency: body.currency,
        };
        let mut tx = self.db.begin().await?;
        let user = sign_up(
            &mut tx,
            &request,
            lang,
            ip.as_deref(),
            system_now(),
            &self.crm_public_url,
        )
        .await?;
        let session = new_session(&mut tx, &call.request.headers, &user, ip.as_deref()).await?;
        tx.commit().await?;
        self.tokens(call, &user, &session)
    }

    async fn switch_branch(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        body: SwitchBranchRequest,
    ) -> Result<LoginResponse, AppError> {
        let session_id = ctx.session_id.ok_or(AppError::SessionRevoked)?;
        let mut tx = self.db.begin().await?;
        ensure_branch_available(&ctx, &mut tx, body.branch_id).await?;
        let user = auth_domain::user_by_id(&mut tx, ctx.user_id, body.branch_id).await?;
        let session = sessions::reissue(&mut tx, session_id, system_now()).await?;
        tx.commit().await?;
        self.tokens(call, &user, &session)
    }
}

impl AppState {
    /// [result] проверки пароля для [username]: неверный пароль (`USER_NOT_FOUND`) засчитывается отдельной
    /// транзакцией — транзакция проверки откатилась вместе с ошибкой — и ошибка уходит дальше (`countingFailures`).
    async fn counting_failures<T>(
        &self,
        username: &str,
        result: Result<T, AppError>,
    ) -> Result<T, AppError> {
        if result
            .as_ref()
            .is_err_and(|err| err.code() == "USER_NOT_FOUND")
        {
            let mut tx = self.db.begin().await?;
            auth_domain::record_failed_login(&mut tx, username, system_now()).await?;
            tx.commit().await?;
        }
        result
    }

    /// Новые токены пользователя [user] в сессии [session]: ставит их в cookie ответа [call] и возвращает телом.
    fn tokens(
        &self,
        call: &mut Call,
        user: &AuthUser,
        session: &IssuedSession,
    ) -> Result<LoginResponse, AppError> {
        let now = system_now();
        let access_token = self
            .jwt
            .access_token(user, session.id, now + ACCESS_TOKEN_TTL);
        let refresh_token =
            self.jwt
                .refresh_token(user.id, user.branch_id, session, now + REFRESH_TOKEN_TTL);
        let secure = self.secure_cookies;
        set_cookie(
            call,
            EMPLOYEE_COOKIE,
            &access_token,
            ACCESS_TOKEN_TTL.as_secs(),
            "/",
            secure,
        )?;
        set_cookie(
            call,
            EMPLOYEE_REFRESH_COOKIE,
            &refresh_token,
            REFRESH_TOKEN_TTL.as_secs(),
            REFRESH_TOKEN_COOKIE_PATH,
            secure,
        )?;
        Ok(LoginResponse {
            access_token,
            refresh_token,
        })
    }
}

/// Филиал [branch_id] — среди филиалов, доступных сотруднику [ctx] в его организации; иначе `BRANCH_ACCESS_DENIED`.
async fn ensure_branch_available(
    ctx: &EmployeeCtx,
    conn: &mut sqlx::PgConnection,
    branch_id: BranchId,
) -> Result<(), AppError> {
    let branches = read::refdata::branches(ctx, conn).await?.branches;
    athletica_core::ensure!(
        branches.iter().any(|branch| branch.id == branch_id),
        "BRANCH_ACCESS_DENIED",
        "Access to branch denied"
    );
    Ok(())
}

/// Открывает сессию пользователя [user] с User-Agent запроса [headers] и IP [ip]; заодно удаляет его сессии,
/// неактивные дольше срока жизни refresh токена (`newSession`).
async fn new_session(
    tx: &mut sqlx::PgConnection,
    headers: &HeaderMap,
    user: &AuthUser,
    ip: Option<&str>,
) -> Result<IssuedSession, AppError> {
    // байты заголовка — ISO-8859-1, как их отдаёт Netty
    let user_agent: Option<String> = headers
        .get(USER_AGENT)
        .map(|value| value.as_bytes().iter().map(|&b| char::from(b)).collect());
    let now = system_now();
    sessions::open(
        tx,
        user.id,
        user.org_id,
        user_agent.as_deref(),
        ip,
        now,
        now - REFRESH_TOKEN_TTL,
    )
    .await
}

/// Refresh токен запроса: заголовок `X-Refresh-Token`, затем cookie [`EMPLOYEE_REFRESH_COOKIE`]
/// (`ApplicationRequest.refreshToken`).
fn refresh_token(headers: &HeaderMap) -> Option<String> {
    match headers.get("x-refresh-token") {
        Some(value) => Some(value.as_bytes().iter().map(|&b| char::from(b)).collect()),
        None => jwt::cookie(headers, EMPLOYEE_REFRESH_COOKIE),
    }
}

/// Добавляет в ответ [call] HttpOnly cookie [name] со значением [value], временем жизни [max_age] секунд и путём
/// [path], с `Secure` при [secure] — запись Ktor `renderSetCookieHeader` для `Cookie(…, SameSite=Strict)`:
/// значение токена в URI-кодировке не меняется, нулевой `Max-Age` велит браузеру удалить cookie.
fn set_cookie(
    call: &mut Call,
    name: &str,
    value: &str,
    max_age: i64,
    path: &str,
    secure: bool,
) -> Result<(), AppError> {
    let secure = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "{name}={value}; Max-Age={max_age}; Path={path}{secure}; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
    );
    let cookie = HeaderValue::try_from(cookie).map_err(anyhow::Error::from)?;
    call.response_headers.append(SET_COOKIE, cookie);
    Ok(())
}
