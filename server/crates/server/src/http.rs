//! Общий HTTP-слой ответов на ошибки — вторая половина `StatusPages` (design.md, D5): неизвестный путь —
//! 404 `NOT_FOUND`, паника обработчика — 500 `INTERNAL_ERROR`. Остальные ответы даёт `IntoResponse` у
//! [`AppError`]; отказы экстракторов маршруты переводят в него через `?` (`From<JsonRejection>` и др.).
//! Предела axum на размер тела (2 МБ) нет: как у Kotlin, размер ограничивает nginx (`client_max_body_size`).

use std::any::Any;

use athletica_core::errors::AppError;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::response::{IntoResponse, Response};
use tower_http::catch_panic::CatchPanicLayer;

/// Роутер [router] с ответом 404 `NOT_FOUND` на неизвестный путь и 500 `INTERNAL_ERROR` на панику,
/// без предела axum на размер тела.
pub fn with_error_handling(router: Router) -> Router {
    router
        .fallback(not_found)
        .layer(DefaultBodyLimit::disable())
        .layer(CatchPanicLayer::custom(panic_response))
}

/// Ответ на путь, которого нет в роутере.
async fn not_found() -> AppError {
    AppError::NotFound
}

/// Ответ на панику обработчика: 500 без подробностей, текст паники — в лог.
fn panic_response(panic: Box<dyn Any + Send + 'static>) -> Response {
    let detail = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("panic");
    AppError::Internal(anyhow::anyhow!("panic in handler: {detail}")).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::values::NonBlankName;
    use axum::body::Body;
    use axum::extract::multipart::MultipartRejection;
    use axum::extract::rejection::{JsonRejection, QueryRejection};
    use axum::extract::{Json, Multipart, Query};
    use axum::http::{Request, StatusCode, header};
    use axum::routing::{get, post};
    use serde::Deserialize;
    use tower::ServiceExt;

    /// Тело запроса с типом-инвариантом и числом.
    #[derive(Deserialize)]
    #[expect(dead_code, reason = "поля только проверяются при разборе")]
    struct CreateRequest {
        name: NonBlankName,
        count: i32,
    }

    /// Query с числом.
    #[derive(Deserialize)]
    #[expect(dead_code, reason = "поле только проверяется при разборе")]
    struct ListQuery {
        limit: i32,
    }

    async fn create(
        body: Result<Json<CreateRequest>, JsonRejection>,
    ) -> Result<&'static str, AppError> {
        let Json(_) = body?;
        Ok("ok")
    }

    async fn list(
        query: Result<Query<ListQuery>, QueryRejection>,
    ) -> Result<&'static str, AppError> {
        let Query(_) = query?;
        Ok("ok")
    }

    async fn upload(
        multipart: Result<Multipart, MultipartRejection>,
    ) -> Result<&'static str, AppError> {
        let mut multipart = multipart?;
        while multipart.next_field().await?.is_some() {}
        Ok("ok")
    }

    fn app() -> Router {
        with_error_handling(
            Router::new()
                .route("/create", post(create))
                .route("/list", get(list))
                .route("/upload", post(upload))
                .route(
                    "/domain",
                    get(|| async {
                        AppError::domain("GROUP_NOT_FOUND", "Группа не найдена")
                    }),
                )
                .route(
                    "/invalid-value",
                    get(|| async { AppError::InvalidValue("value too long".into()) }),
                )
                .route("/revoked", get(|| async { AppError::SessionRevoked }))
                .route("/blocked", get(|| async { AppError::EmployeeBlocked }))
                .route("/unauthorized", get(|| async { AppError::Unauthorized }))
                .route(
                    "/internal",
                    get(|| async { AppError::Internal(anyhow::anyhow!("DB_DOWN")) }),
                )
                .route("/panic", get(|| async { panic!("boom") })),
        )
    }

    /// Статус и тело ответа приложения на [request].
    async fn call(request: Request<Body>) -> (StatusCode, String) {
        let response = app().oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn get_path(path: &str) -> (StatusCode, String) {
        call(Request::get(path).body(Body::empty()).unwrap()).await
    }

    async fn post_json(body: &'static str) -> (StatusCode, String) {
        let request = Request::post("/create")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap();
        call(request).await
    }

    const INVALID_REQUEST: &str =
        r#"{"code":"INVALID_REQUEST","message":"Invalid request","fields":null}"#;

    #[tokio::test]
    async fn valid_json_passes() {
        assert_eq!(
            post_json(r#"{"name":"Группа","count":1}"#).await,
            (StatusCode::OK, "ok".into())
        );
    }

    #[tokio::test]
    async fn body_over_axum_default_limit_passes() {
        let name = "я".repeat(2 * 1024 * 1024);
        let request = Request::post("/create")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(format!(r#"{{"name":"{name}","count":1}}"#)))
            .unwrap();
        assert_eq!(call(request).await, (StatusCode::OK, "ok".into()));
    }

    #[tokio::test]
    async fn broken_json_is_invalid_request() {
        assert_eq!(
            post_json(r#"{"name":"#).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn wrong_field_type_is_invalid_request() {
        assert_eq!(
            post_json(r#"{"name":"Группа","count":"one"}"#).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn missing_field_is_invalid_request() {
        assert_eq!(
            post_json(r#"{"name":"Группа"}"#).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn broken_invariant_is_invalid_request() {
        assert_eq!(
            post_json(r#"{"name":"  ","count":1}"#).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn missing_content_type_is_invalid_request() {
        let request = Request::post("/create")
            .body(Body::from(r#"{"name":"a","count":1}"#))
            .unwrap();
        assert_eq!(
            call(request).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn bad_query_is_invalid_request() {
        assert_eq!(
            get_path("/list?limit=10").await,
            (StatusCode::OK, "ok".into())
        );
        assert_eq!(
            get_path("/list?limit=ten").await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
        assert_eq!(
            get_path("/list").await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn bad_multipart_is_invalid_request() {
        let no_boundary = Request::post("/upload")
            .header(header::CONTENT_TYPE, "multipart/form-data")
            .body(Body::from("x"))
            .unwrap();
        assert_eq!(
            call(no_boundary).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );

        let broken_body = Request::post("/upload")
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=X")
            .body(Body::from(
                "--X\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nunterminated",
            ))
            .unwrap();
        assert_eq!(
            call(broken_body).await,
            (StatusCode::BAD_REQUEST, INVALID_REQUEST.into())
        );
    }

    #[tokio::test]
    async fn unknown_path_is_not_found() {
        assert_eq!(
            get_path("/api/unknown").await,
            (
                StatusCode::NOT_FOUND,
                r#"{"code":"NOT_FOUND","message":"Resource not found","fields":null}"#.into()
            )
        );
    }

    #[tokio::test]
    async fn domain_error_and_invalid_value_are_400() {
        assert_eq!(
            get_path("/domain").await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":"GROUP_NOT_FOUND","message":"Группа не найдена","fields":null}"#.into()
            )
        );
        assert_eq!(
            get_path("/invalid-value").await,
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":"INVALID_VALUE","message":"Invalid value","fields":null}"#.into()
            )
        );
    }

    #[tokio::test]
    async fn auth_failures_are_401_text() {
        for path in ["/revoked", "/blocked", "/unauthorized"] {
            assert_eq!(
                get_path(path).await,
                (StatusCode::UNAUTHORIZED, "Token expired or invalid".into())
            );
        }
    }

    #[tokio::test]
    async fn internal_error_and_panic_are_500() {
        let internal =
            r#"{"code":"INTERNAL_ERROR","message":"Something went wrong","fields":null}"#;
        assert_eq!(
            get_path("/internal").await,
            (StatusCode::INTERNAL_SERVER_ERROR, internal.into())
        );
        assert_eq!(
            get_path("/panic").await,
            (StatusCode::INTERNAL_SERVER_ERROR, internal.into())
        );
    }
}
