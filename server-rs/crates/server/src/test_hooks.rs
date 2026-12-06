//! Тестовые маршруты стенда e2e — аналог `routes/TestHooksRoutes.kt` (design.md, D13). Вне спеки; есть,
//! только если задан токен; запрос без заголовка [`TEST_HOOKS_HEADER`] с этим токеном получает 404, как будто
//! маршрута нет. Пока Rust-сервер не обслуживает воркеры, здесь только `clock`: `jobs/run` и `drain` — у Kotlin.

use std::sync::Arc;

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Json, State};
use axum::http::HeaderMap;
use axum::routing::post;
use jiff::Timestamp;
use serde::Deserialize;

use crate::state::AppState;

/// Заголовок, в котором стенд передаёт токен тестовых хуков.
pub const TEST_HOOKS_HEADER: &str = "X-Test-Hooks-Token";

/// Маршруты `/api/test/…` для токена [token].
pub fn test_hooks_routes(token: String) -> Router<Arc<AppState>> {
    let token = Arc::new(token);
    Router::new().route(
        "/api/test/clock",
        post(move |state, headers, body| set_clock(token.clone(), state, headers, body)),
    )
}

/// Тело `POST /api/test/clock`: новый момент бизнес-часов.
#[derive(Deserialize)]
struct TestClockRequest {
    /// Момент, на который переводятся часы (ISO-8601).
    now: Timestamp,
}

/// Переводит бизнес-часы на момент из тела; часы не тестовые — `TEST_CLOCK_UNAVAILABLE`, назад —
/// `TEST_CLOCK_BACKWARDS`. Токен проверяется до разбора тела.
async fn set_clock(
    token: Arc<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<TestClockRequest>, JsonRejection>,
) -> Result<(), AppError> {
    let header = headers.get(TEST_HOOKS_HEADER).and_then(|v| v.to_str().ok());
    athletica_core::ensure!(header == Some(token.as_str()), AppError::NotFound);
    let clock = athletica_core::ensure_some!(
        &state.test_clock,
        "TEST_CLOCK_UNAVAILABLE",
        "Часы сервера не тестовые"
    );
    let Json(request) = body?;
    clock.set(request.now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use crate::config::Config;

    /// Состояние без базы с токеном тестовых хуков [token].
    fn state(token: &str) -> Arc<AppState> {
        let token = token.to_owned();
        let config =
            Config::from_lookup(|name| (name == "E2E_TEST_HOOKS_TOKEN").then(|| token.clone()))
                .unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        Arc::new(AppState::new(&config, db).unwrap())
    }

    /// Статус и тело ответа на `POST /api/test/clock` с телом [body] и токеном [token].
    async fn set(state: &Arc<AppState>, token: Option<&str>, body: &str) -> (StatusCode, String) {
        let mut request =
            Request::post("/api/test/clock").header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header(TEST_HOOKS_HEADER, token);
        }
        let response = crate::app(state.clone())
            .oneshot(request.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    const NOT_FOUND: &str = r#"{"code":"NOT_FOUND","message":"Resource not found"}"#;

    #[tokio::test]
    async fn sets_business_clock_with_token() {
        let state = state("secret");
        let target: Timestamp = "2099-02-01T00:00:00Z".parse().unwrap();
        assert_eq!(
            set(&state, Some("secret"), r#"{"now":"2099-02-01T00:00:00Z"}"#).await,
            (StatusCode::OK, String::new())
        );
        let now = state.clock.now();
        assert!(
            now >= target && now < target + jiff::SignedDuration::from_secs(5),
            "{now}"
        );
    }

    #[tokio::test]
    async fn without_token_is_not_found_and_clock_is_kept() {
        let state = state("secret");
        let body = r#"{"now":"2099-02-01T00:00:00Z"}"#;
        assert_eq!(
            set(&state, None, body).await,
            (StatusCode::NOT_FOUND, NOT_FOUND.into())
        );
        assert_eq!(
            set(&state, Some("wrong"), body).await,
            (StatusCode::NOT_FOUND, NOT_FOUND.into())
        );
        assert!(state.clock.now() < "2099-01-01T00:00:00Z".parse().unwrap());
    }

    #[tokio::test]
    async fn without_configured_token_there_is_no_route() {
        let state = state(" ");
        assert!(state.test_clock.is_none());
        assert_eq!(
            set(&state, Some(" "), r#"{"now":"2099-02-01T00:00:00Z"}"#).await,
            (StatusCode::NOT_FOUND, NOT_FOUND.into())
        );
    }

    #[tokio::test]
    async fn backwards_and_bad_body_are_400() {
        let state = state("secret");
        set(&state, Some("secret"), r#"{"now":"2099-02-01T00:00:00Z"}"#).await;
        let (status, body) = set(&state, Some("secret"), r#"{"now":"2099-01-01T00:00:00Z"}"#).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body.contains(r#""code":"TEST_CLOCK_BACKWARDS""#), "{body}");
        assert_eq!(
            set(&state, Some("secret"), r#"{"now":"завтра"}"#).await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":"INVALID_REQUEST","message":"Invalid request"}"#.into()
            )
        );
    }
}
