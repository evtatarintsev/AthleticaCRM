//! Вход в кабинет клиента — реализация `ClientAppAuthApi` (аналог `routes/ClientAppAuthRoutes.kt`): запрос кода
//! и звонка, вход и обновление без токена; выход, сеансы аккаунта и удаление аккаунта — под токеном кабинета.
//! Веб-кабинет получает токены в HttpOnly cookie, мобильное приложение (`/mobile/login`, `/mobile/refresh`) — в
//! теле ответа. Сроки кодов, сеансов и токенов — системное время ([`system_now`]): сдвиг бизнес-часов на стенде
//! не должен разлогинивать; бизнес-часы — только у уведомления о долге при оплате входа.

use std::sync::Arc;

use api::generated::client_app_auth::{ClientAppAuthApi, client_app_auth_routes};
use api::generated::models::{
    ClientAppLoginRequest, ClientAppRefreshRequest, ClientAppRequestCallRequest,
    ClientAppRequestCallResponse, ClientAppRequestCodeRequest, ClientAppRequestCodeResponse,
    ClientAppSessionsResponse, ClientAppTerminateSessionRequest, ClientAppTokensResponse,
};
use api::support::Call;
use athletica_core::auth::ClientAccountCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccountId, ClientAppSessionId};
use axum::Router;
use domain::clientapp::codes::CodeIssue;
use domain::clientapp::connections;
use domain::clientapp::sessions;
use domain::clientapp::sign_in::{self, CallRequest, SignIn, SignedIn};
use i18n::auth::CANNOT_TERMINATE_CURRENT_SESSION;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::api::{set_cookie, user_agent};
use crate::auth::jwt::{
    CLAIM_ACCOUNT_ID, CLAIM_SESSION_ID, CLAIM_TYPE, CLIENT_COOKIE, CLIENT_REFRESH_COOKIE,
    TYPE_REFRESH, cookie,
};
use crate::auth::{
    CLIENT_ACCESS_TOKEN_TTL, CLIENT_REFRESH_TOKEN_TTL, client_ip, kotlin_uuid, system_now,
};
use crate::lang::lang_from_headers;
use crate::state::AppState;

/// Путь access cookie кабинета: всё клиентское API.
const ACCESS_COOKIE_PATH: &str = "/api/client-app";
/// Путь refresh cookie кабинета: только маршрут обновления.
const REFRESH_COOKIE_PATH: &str = "/api/client-app/auth/refresh";

/// Маршруты `ClientAppAuthApi` над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    client_app_auth_routes(state.clone(), state.clone())
}

impl ClientAppAuthApi for AppState {
    async fn account_delete(&self, call: &mut Call, ctx: ClientAccountCtx) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        connections::delete_account(&ctx, &mut tx, system_now()).await?;
        tx.commit().await?;
        self.client_clear_cookies(call)
    }

    async fn login(&self, call: &mut Call, body: ClientAppLoginRequest) -> Result<(), AppError> {
        let signed_in = self.client_signed_in(call, &body).await?;
        self.client_set_cookies(call, &signed_in)
    }

    async fn logout(&self, call: &mut Call, ctx: ClientAccountCtx) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        sessions::delete(&mut tx, ctx.session_id, ctx.account_id).await?;
        tx.commit().await?;
        self.client_clear_cookies(call)
    }

    async fn mobile_login(
        &self,
        call: &mut Call,
        body: ClientAppLoginRequest,
    ) -> Result<ClientAppTokensResponse, AppError> {
        let signed_in = self.client_signed_in(call, &body).await?;
        Ok(self.client_tokens(&signed_in))
    }

    async fn mobile_refresh(
        &self,
        call: &mut Call,
        body: ClientAppRefreshRequest,
    ) -> Result<ClientAppTokensResponse, AppError> {
        let signed_in = self
            .client_refreshed(call, Some(&body.refresh_token))
            .await?;
        Ok(self.client_tokens(&signed_in))
    }

    async fn refresh(&self, call: &mut Call) -> Result<(), AppError> {
        let token = cookie(&call.request.headers, CLIENT_REFRESH_COOKIE);
        let signed_in = self.client_refreshed(call, token.as_deref()).await?;
        self.client_set_cookies(call, &signed_in)
    }

    async fn request_call(
        &self,
        call: &mut Call,
        body: ClientAppRequestCallRequest,
    ) -> Result<ClientAppRequestCallResponse, AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let ip = client_ip(&call.request);
        let result = self
            .client_sign_in()
            .request_call(&body.phone, ip.as_deref(), lang, system_now())
            .await?;
        let terms_version = self.client_app.terms_version.clone();
        Ok(match result {
            CallRequest::Started {
                retry_after,
                call_phone,
                call_phone_html,
                expires_in,
                secret,
            } => ClientAppRequestCallResponse {
                started: true,
                retry_after_seconds: retry_after.as_secs(),
                call_phone: Some(call_phone),
                call_phone_html,
                expires_in_seconds: expires_in.as_secs(),
                terms_version,
                call_secret: Some(secret),
            },
            CallRequest::RateLimited { retry_after } => ClientAppRequestCallResponse {
                started: false,
                retry_after_seconds: retry_after.as_secs(),
                call_phone: None,
                call_phone_html: None,
                expires_in_seconds: 0,
                terms_version,
                call_secret: None,
            },
        })
    }

    async fn request_code(
        &self,
        call: &mut Call,
        body: ClientAppRequestCodeRequest,
    ) -> Result<ClientAppRequestCodeResponse, AppError> {
        let lang = lang_from_headers(&call.request.headers);
        let (phone, issue) = self
            .client_sign_in()
            .request_code(&body.phone, lang, system_now())
            .await?;
        let retry_after_seconds = issue.retry_after().as_secs();
        let sent = matches!(issue, CodeIssue::Issued { .. });
        if let CodeIssue::Issued { id, code, .. } = issue {
            let (db, sender, config, clock) = (
                self.db.clone(),
                self.code_sender.clone(),
                self.client_app.clone(),
                self.clock.clone(),
            );
            tokio::spawn(async move {
                sign_in::deliver(&db, &*sender, &config, &phone, id, &code, clock.now()).await;
            });
        }
        Ok(ClientAppRequestCodeResponse {
            sent,
            retry_after_seconds,
            terms_version: self.client_app.terms_version.clone(),
        })
    }

    async fn sessions(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
    ) -> Result<ClientAppSessionsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let since = system_now() - CLIENT_REFRESH_TOKEN_TTL;
        read::clientapp::sessions(&ctx, &mut conn, since).await
    }

    async fn sessions_terminate(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: ClientAppTerminateSessionRequest,
    ) -> Result<(), AppError> {
        athletica_core::ensure!(
            body.session_id != ctx.session_id,
            "CANNOT_TERMINATE_CURRENT_SESSION",
            CANNOT_TERMINATE_CURRENT_SESSION.get(ctx.lang)
        );
        let mut tx = self.db.begin().await?;
        sessions::delete(&mut tx, body.session_id, ctx.account_id).await?;
        Ok(tx.commit().await?)
    }

    async fn sessions_terminate_others(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        sessions::delete_others(&mut tx, ctx.account_id, ctx.session_id).await?;
        Ok(tx.commit().await?)
    }
}

impl AppState {
    /// Вход в кабинет над базой, проверкой звонком и настройками кабинета.
    fn client_sign_in(&self) -> SignIn<'_> {
        SignIn {
            db: &self.db,
            call_check: &*self.call_check,
            config: &self.client_app,
            session_ttl: CLIENT_REFRESH_TOKEN_TTL,
        }
    }

    /// Вход по коду или звонку из [request]: сеанс запоминает `User-Agent` и IP запроса [call].
    async fn client_signed_in(
        &self,
        call: &Call,
        request: &ClientAppLoginRequest,
    ) -> Result<SignedIn, AppError> {
        let headers = &call.request.headers;
        self.client_sign_in()
            .login(
                &request.phone,
                request.code.as_deref(),
                request.call_secret.as_deref(),
                request.accepted_terms_version.as_deref(),
                user_agent(headers).as_deref(),
                client_ip(&call.request).as_deref(),
                lang_from_headers(headers),
                system_now(),
                self.clock.now(),
            )
            .await
    }

    /// Новые токены сеанса по refresh токену [raw] (ротация refresh) с адреса запроса [call]. Нет токена, не
    /// подписан, истёк, не refresh или сеанс завершён — [`AppError::SessionRevoked`] (HTTP 401); предъявленный
    /// заменённый токен вне окна гонки завершает сеанс.
    async fn client_refreshed(&self, call: &Call, raw: Option<&str>) -> Result<SignedIn, AppError> {
        let claims = raw
            .and_then(|token| self.jwt.client_claims(token))
            .filter(|claims| claims.get(CLAIM_TYPE).and_then(Value::as_str) == Some(TYPE_REFRESH))
            .ok_or(AppError::SessionRevoked)?;
        let uuid =
            |name: &str| -> Option<Uuid> { claims.get(name)?.as_str().and_then(kotlin_uuid) };
        let (account_id, session_id, jti) =
            match (uuid(CLAIM_ACCOUNT_ID), uuid(CLAIM_SESSION_ID), uuid("jti")) {
                (Some(account), Some(session), Some(jti)) => (
                    ClientAppAccountId(account),
                    ClientAppSessionId(session),
                    jti,
                ),
                _ => return Err(AppError::SessionRevoked),
            };
        let ip = client_ip(&call.request);
        let mut tx = self.db.begin().await?;
        let session = sessions::rotate(
            &mut tx,
            session_id,
            account_id,
            jti,
            ip.as_deref(),
            system_now(),
        )
        .await?;
        tx.commit().await?;
        let session = athletica_core::ensure_some!(session, AppError::SessionRevoked);
        Ok(SignedIn {
            account_id,
            session,
        })
    }

    /// Токены сеанса [signed_in] в теле ответа мобильному приложению.
    fn client_tokens(&self, signed_in: &SignedIn) -> ClientAppTokensResponse {
        let now = system_now();
        ClientAppTokensResponse {
            access_token: self.jwt.client_access_token(
                signed_in.account_id,
                signed_in.session.id,
                now + CLIENT_ACCESS_TOKEN_TTL,
            ),
            refresh_token: self.jwt.client_refresh_token(
                signed_in.account_id,
                &signed_in.session,
                now + CLIENT_REFRESH_TOKEN_TTL,
            ),
        }
    }

    /// Ставит в ответ [call] HttpOnly cookie кабинета с токенами сеанса [signed_in]: `SameSite=Strict`, без
    /// `Domain` — только хост кабинета; access — на `/api/client-app`, refresh — только на маршрут обновления.
    fn client_set_cookies(&self, call: &mut Call, signed_in: &SignedIn) -> Result<(), AppError> {
        let tokens = self.client_tokens(signed_in);
        let secure = self.secure_cookies;
        set_cookie(
            call,
            CLIENT_COOKIE,
            &tokens.access_token,
            CLIENT_ACCESS_TOKEN_TTL.as_secs(),
            ACCESS_COOKIE_PATH,
            secure,
        )?;
        set_cookie(
            call,
            CLIENT_REFRESH_COOKIE,
            &tokens.refresh_token,
            CLIENT_REFRESH_TOKEN_TTL.as_secs(),
            REFRESH_COOKIE_PATH,
            secure,
        )
    }

    /// Удаляет cookie кабинета в ответе [call] (выход и удаление аккаунта).
    fn client_clear_cookies(&self, call: &mut Call) -> Result<(), AppError> {
        let secure = self.secure_cookies;
        set_cookie(call, CLIENT_COOKIE, "", 0, ACCESS_COOKIE_PATH, secure)?;
        set_cookie(
            call,
            CLIENT_REFRESH_COOKIE,
            "",
            0,
            REFRESH_COOKIE_PATH,
            secure,
        )
    }
}
