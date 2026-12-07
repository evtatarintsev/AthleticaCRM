//! Сгенерированные роутеры как роуты ktor-эмиттера: контекст до разбора запроса (401 раньше 400),
//! отказ разбора тела, query, path и multipart — 400 `INVALID_REQUEST`, у повторённого параметра — первое
//! значение, `void` — 200 и `{}`, заголовки реализации — в ответе.
#![allow(clippy::unwrap_used, reason = "тест: падение и есть провал")]

use std::sync::Arc;

use api::generated::models::{
    CreateSessionRequest, RescheduleSessionRequest, SessionDetailResponse,
    SetSessionEmployeesRequest, UploadResponse,
};
use api::generated::sessions::{SessionsApi, sessions_routes};
use api::generated::uploads::{UploadsApi, uploads_routes};
use api::support::Call;
use athletica_core::auth::{AuthResolver, ClientAccountCtx, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, SessionId, UploadId};
use athletica_core::testing::employee_ctx;
use axum::Router;
use axum::body::Body;
use axum::extract::Multipart;
use axum::http::request::Parts;
use axum::http::{HeaderValue, Request, StatusCode, header};
use tower::ServiceExt;

/// Резолвер: сотрудник — по заголовку `Authorization: Bearer ok`, кабинет — никогда.
struct Auth;

impl AuthResolver for Auth {
    async fn employee(&self, parts: &Parts) -> Result<EmployeeCtx, AppError> {
        match parts.headers.get(header::AUTHORIZATION) {
            Some(value) if value == "Bearer ok" => Ok(employee_ctx(OrgId::generate())),
            _ => Err(AppError::Unauthorized),
        }
    }

    async fn client_account(&self, _parts: &Parts) -> Result<ClientAccountCtx, AppError> {
        Err(AppError::Unauthorized)
    }
}

/// Реализация, которая отвечает бизнес-ошибкой `SEEN` с разобранными аргументами в сообщении.
struct Api;

fn seen(message: String) -> AppError {
    AppError::domain("SEEN", message)
}

impl SessionsApi for Api {
    async fn create(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        _: CreateSessionRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        Err(AppError::NotFound)
    }

    async fn detail(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        id: SessionId,
    ) -> Result<SessionDetailResponse, AppError> {
        Err(seen(id.to_string()))
    }

    async fn set_employees(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        _: SetSessionEmployeesRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        Err(AppError::NotFound)
    }

    async fn cancel(&self, call: &mut Call, _: EmployeeCtx, _: SessionId) -> Result<(), AppError> {
        call.response_headers
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        Ok(())
    }

    async fn reschedule(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        id: SessionId,
        body: RescheduleSessionRequest,
    ) -> Result<SessionDetailResponse, AppError> {
        Err(seen(format!(
            "{id} {} {}",
            body.new_date, body.new_start_time
        )))
    }
}

impl UploadsApi for Api {
    async fn upload(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        mut body: Multipart,
    ) -> Result<UploadResponse, AppError> {
        let field = body.next_field().await?.unwrap();
        let name = field.file_name().unwrap().to_owned();
        let content_type = field.content_type().unwrap().to_owned();
        let bytes = field.bytes().await?;
        Ok(UploadResponse {
            id: UploadId::generate(),
            url: "u".into(),
            original_name: name,
            content_type,
            size_bytes: i64::try_from(bytes.len()).unwrap(),
        })
    }

    async fn info(
        &self,
        _: &mut Call,
        _: EmployeeCtx,
        id: UploadId,
    ) -> Result<UploadResponse, AppError> {
        Err(seen(id.to_string()))
    }
}

const ID: &str = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

fn app() -> Router {
    sessions_routes(Arc::new(Api), Arc::new(Auth))
        .merge(uploads_routes(Arc::new(Api), Arc::new(Auth)))
}

/// Статус, заголовки и тело ответа на запрос [request].
async fn send(request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, String) {
    let response = app().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, headers, String::from_utf8(body.to_vec()).unwrap())
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri)
        .header(header::AUTHORIZATION, "Bearer ok")
        .body(Body::empty())
        .unwrap()
}

fn post_json(uri: &str, body: &str) -> Request<Body> {
    Request::post(uri)
        .header(header::AUTHORIZATION, "Bearer ok")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

const INVALID_REQUEST: &str =
    r#"{"code":"INVALID_REQUEST","message":"Invalid request","fields":null}"#;

#[tokio::test]
async fn context_is_resolved_before_the_body() {
    let request = Request::post(format!("/api/sessions/{ID}/reschedule"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{broken"))
        .unwrap();
    let (status, _, body) = send(request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body, "Token expired or invalid");
}

#[tokio::test]
async fn body_is_parsed_with_unknown_fields_ignored() {
    let uri = format!("/api/sessions/{ID}/reschedule");
    let valid = format!(
        r#"{{"newDate":"2026-03-01","newStartTime":"10:00:00","newEndTime":"11:00","newHallId":"{ID}","extra":1}}"#
    );
    let (status, _, body) = send(post_json(&uri, &valid)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body,
        format!(r#"{{"code":"SEEN","message":"{ID} 2026-03-01 10:00","fields":null}}"#)
    );

    // повторённый ключ — последнее значение, как kotlinx; `id` в query не подменяет путь (`call.pathParameters`)
    let repeated = valid.replace(
        r#""newDate":"2026-03-01""#,
        r#""newDate":"garbage","newDate":"2026-03-01""#,
    );
    let other = "0190a1b2-c3d4-7e5f-8a9b-000000000000";
    let (status, _, body) = send(post_json(&format!("{uri}?id={other}"), &repeated)).await;
    assert_eq!(
        (status, body),
        (
            StatusCode::BAD_REQUEST,
            format!(r#"{{"code":"SEEN","message":"{ID} 2026-03-01 10:00","fields":null}}"#)
        )
    );

    let bad_date = valid.replace("2026-03-01", "2026-03-01T10:00");
    for body in ["{broken", "[]", bad_date.as_str()] {
        assert_eq!(
            send(post_json(&uri, body)).await.2,
            INVALID_REQUEST,
            "{body}"
        );
    }
    let plain = Request::post(&uri)
        .header(header::AUTHORIZATION, "Bearer ok")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(valid))
        .unwrap();
    assert_eq!(send(plain).await.2, INVALID_REQUEST);
}

#[tokio::test]
async fn query_takes_first_value_and_rejects_bad_ids() {
    let (_, _, body) = send(get(&format!("/api/sessions/detail?id={ID}&id=garbage"))).await;
    assert_eq!(
        body,
        format!(r#"{{"code":"SEEN","message":"{ID}","fields":null}}"#)
    );

    for uri in [
        "/api/sessions/detail".to_owned(),
        format!("/api/sessions/detail?id=%7B{ID}%7D"),
        format!("/api/sessions/detail?id=urn:uuid:{ID}"),
    ] {
        let (status, _, body) = send(get(&uri)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(body, INVALID_REQUEST, "{uri}");
    }
}

#[tokio::test]
async fn void_answers_empty_object_with_implementation_headers() {
    let (status, headers, body) = send(post_json(&format!("/api/sessions/{ID}/cancel"), "")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "{}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");

    let (status, _, body) = send(post_json("/api/sessions/not-a-uuid/cancel", "")).await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::BAD_REQUEST, INVALID_REQUEST)
    );
}

#[tokio::test]
async fn multipart_goes_to_the_implementation() {
    let boundary = "XyZ";
    let form = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n--{boundary}--\r\n"
    );
    let request = Request::post("/api/upload")
        .header(header::AUTHORIZATION, "Bearer ok")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(form))
        .unwrap();
    let (status, _, body) = send(request).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["originalName"], "a.txt");
    assert_eq!(json["contentType"], "text/plain");
    assert_eq!(json["sizeBytes"], 5);

    let not_multipart = post_json("/api/upload", "{}");
    assert_eq!(send(not_multipart).await.2, INVALID_REQUEST);
}
