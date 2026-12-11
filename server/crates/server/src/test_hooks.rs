//! Тестовые маршруты стенда e2e — аналог `routes/TestHooksRoutes.kt` (design.md, D13). Вне спеки; есть,
//! только если задан токен; запрос без заголовка [`TEST_HOOKS_HEADER`] с этим токеном получает 404, как будто
//! маршрута нет. `clock` переводит бизнес-часы, `jobs/run` выполняет один проход фоновой задачи, `drain` дожимает
//! outbox ([`crate::workers::Workers`]). nginx стенда публикует их общей `location /api/`.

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
    let (clock_token, jobs_token, drain_token) = (token.clone(), token.clone(), token);
    Router::new()
        .route(
            "/api/test/clock",
            post(move |state, headers, body| set_clock(clock_token.clone(), state, headers, body)),
        )
        .route(
            "/api/test/jobs/run",
            post(move |state, headers, body| run_job(jobs_token.clone(), state, headers, body)),
        )
        .route(
            "/api/test/drain",
            post(move |state, headers| drain(drain_token.clone(), state, headers)),
        )
}

/// Проверяет токен тестовых хуков в заголовках [headers]; при несовпадении — 404, как будто маршрута нет.
fn check_token(token: &str, headers: &HeaderMap) -> Result<(), AppError> {
    let header = headers.get(TEST_HOOKS_HEADER).and_then(|v| v.to_str().ok());
    athletica_core::ensure!(header == Some(token), AppError::NotFound);
    Ok(())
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
    check_token(&token, &headers)?;
    let clock = athletica_core::ensure_some!(
        &state.test_clock,
        "TEST_CLOCK_UNAVAILABLE",
        "Часы сервера не тестовые"
    );
    let Json(request) = body?;
    clock.set(request.now)
}

/// Тело `POST /api/test/jobs/run`: имя фоновой задачи.
#[derive(Deserialize)]
struct TestJobRequest {
    /// `memberships`, `overdue-journals` или `schedule-sync`.
    job: String,
}

/// Синхронно выполняет один проход фоновой задачи из тела; неизвестное имя — `TEST_JOB_UNKNOWN`.
async fn run_job(
    token: Arc<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Result<Json<TestJobRequest>, JsonRejection>,
) -> Result<(), AppError> {
    check_token(&token, &headers)?;
    let Json(request) = body?;
    state.workers.run_job_once(&request.job).await
}

/// Синхронно обрабатывает отложенные эффекты: доменные события и письма.
async fn drain(
    token: Arc<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(), AppError> {
    check_token(&token, &headers)?;
    state.workers.drain().await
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
        post_hook(state, "/api/test/clock", token, body).await
    }

    /// Статус и тело ответа на `POST` [path] с телом [body] и токеном [token].
    async fn post_hook(
        state: &Arc<AppState>,
        path: &str,
        token: Option<&str>,
        body: &str,
    ) -> (StatusCode, String) {
        let mut request = Request::post(path).header("content-type", "application/json");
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

    const NOT_FOUND: &str = r#"{"code":"NOT_FOUND","message":"Resource not found","fields":null}"#;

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
                r#"{"code":"INVALID_REQUEST","message":"Invalid request","fields":null}"#.into()
            )
        );
    }

    #[tokio::test]
    async fn jobs_and_drain_without_token_are_not_found() {
        let state = state("secret");
        for path in ["/api/test/jobs/run", "/api/test/drain"] {
            for token in [None, Some("wrong")] {
                assert_eq!(
                    post_hook(&state, path, token, r#"{"job":"memberships"}"#).await,
                    (StatusCode::NOT_FOUND, NOT_FOUND.into()),
                    "{path}"
                );
            }
        }
    }

    #[tokio::test]
    async fn unknown_job_and_bad_body_are_400() {
        let state = state("secret");
        assert_eq!(
            post_hook(
                &state,
                "/api/test/jobs/run",
                Some("secret"),
                r#"{"job":"nope"}"#
            )
            .await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":"TEST_JOB_UNKNOWN","message":"Неизвестная фоновая задача: nope","fields":null}"#
                    .into()
            )
        );
        assert_eq!(
            post_hook(&state, "/api/test/jobs/run", Some("secret"), "{}").await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":"INVALID_REQUEST","message":"Invalid request","fields":null}"#.into()
            )
        );
    }

    #[tokio::test]
    async fn drain_sends_queued_letters() {
        use crate::workers::Workers;
        use crate::workers::testing::StubMailbox;

        let db = athletica_core::testing::TestDb::new().await.unwrap();
        let org = db.ctx().await.unwrap().org_id;
        let mut conn = db.pool.acquire().await.unwrap();
        domain::mail::enqueue(
            &mut conn,
            org,
            &domain::mail::employee_access_email("Анна", "anna@example.com", "pw"),
        )
        .await
        .unwrap();
        let config =
            Config::from_lookup(|name| (name == "E2E_TEST_HOOKS_TOKEN").then(|| "secret".into()))
                .unwrap();
        let mailbox = Arc::new(StubMailbox::default());
        let state = Arc::new(AppState {
            workers: Arc::new(Workers::new(
                db.pool.clone(),
                crate::workers::testing::clock(),
                mailbox.clone(),
            )),
            ..AppState::new(&config, db.pool.clone()).unwrap()
        });

        assert_eq!(
            post_hook(&state, "/api/test/drain", Some("secret"), "").await,
            (StatusCode::OK, String::new())
        );
        assert_eq!(mailbox.sent().len(), 1);
        let status: String = sqlx::query_scalar("SELECT status FROM org_emails")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(status, "SENT");
    }

    #[tokio::test]
    async fn every_job_runs_by_name_on_stand_clock() {
        use domain::memberships::Membership;
        use domain::testing::{Issue, MembershipFixture};
        use jiff::civil::date;

        let f = MembershipFixture::new().await.unwrap();
        let issue = Issue {
            issued_on: date(2099, 1, 1),
            ..Issue::default()
        };
        let id = f
            .issue(f.client().await.unwrap(), issue)
            .await
            .unwrap()
            .terms()
            .id;
        let config =
            Config::from_lookup(|name| (name == "E2E_TEST_HOOKS_TOKEN").then(|| "secret".into()))
                .unwrap();
        let state = Arc::new(AppState::new(&config, f.db.pool.clone()).unwrap());
        let ok = (StatusCode::OK, String::new());
        let body = |job: &str| format!(r#"{{"job":"{job}"}}"#);
        let path = "/api/test/jobs/run";
        let expiration_reported = || {
            sqlx::query_scalar::<_, bool>(
                "SELECT expiration_reported_at IS NOT NULL FROM memberships WHERE id = $1",
            )
            .bind(id)
            .fetch_one(&f.db.pool)
        };

        set(&state, Some("secret"), r#"{"now":"2099-01-31T12:00:00Z"}"#).await;
        assert_eq!(
            post_hook(&state, path, Some("secret"), &body("memberships")).await,
            ok
        );
        assert!(!expiration_reported().await.unwrap());

        set(&state, Some("secret"), r#"{"now":"2099-02-01T12:00:00Z"}"#).await;
        assert_eq!(
            post_hook(&state, path, Some("secret"), &body("memberships")).await,
            ok
        );
        assert!(expiration_reported().await.unwrap());
        assert!(matches!(f.reload(id).await.unwrap(), Membership::Active(_)));

        for job in ["overdue-journals", "schedule-sync"] {
            assert_eq!(
                post_hook(&state, path, Some("secret"), &body(job)).await,
                ok,
                "{job}"
            );
        }
    }
}
