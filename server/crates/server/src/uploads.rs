//! Загрузка файлов — реализация `UploadsApi` (аналог `routes/UploadRoutes.kt` и `uploadFile`): файл из
//! `multipart/form-data` кладётся в хранилище, его метаданные — в `uploads`, ответ несёт подписанную ссылку
//! на час. Ответ со ссылкой браузер не кеширует: срок свежести держит только CRM, иначе сроки кешей сложились
//! бы и ссылка жила бы в интерфейсе дольше срока.

use std::sync::Arc;

use api::generated::models::UploadResponse;
use api::generated::uploads::{UploadsApi, uploads_routes};
use api::support::Call;
use athletica_core::auth::{AuthResolver, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::UploadId;
use athletica_core::values::kotlin_trim;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Multipart};
use axum::http::{HeaderValue, header};
use domain::audit::{self, AuditAction};
use domain::uploads::{self, UploadAuthor};
use i18n::uploads::{FILE_NOT_IN_REQUEST, UPLOAD_NOT_FOUND};

use crate::state::AppState;

/// Наибольшее тело запроса загрузки: 50 МиБ — `formFieldLimit` Ktor по умолчанию. Kotlin ограничивает каждую
/// часть формы, здесь — тело целиком; перед сервером nginx всё равно режет тело на 11 МБ.
const MAX_UPLOAD_BODY_BYTES: usize = 50 * 1024 * 1024;

/// Маршруты загрузок над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    router(state.clone(), state.clone())
}

/// Маршруты загрузок с проверкой токена [auth] и лимитом тела [`MAX_UPLOAD_BODY_BYTES`].
fn router<R: AuthResolver>(state: Arc<AppState>, auth: Arc<R>) -> Router {
    uploads_routes(state, auth).layer(DefaultBodyLimit::max(MAX_UPLOAD_BODY_BYTES))
}

impl UploadsApi for AppState {
    async fn upload(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        mut body: Multipart,
    ) -> Result<UploadResponse, AppError> {
        let mut file = None;
        while let Some(field) = body.next_field().await? {
            let Some(name) = field.file_name() else {
                continue;
            };
            let original_name = if kotlin_trim(name).is_empty() {
                "file"
            } else {
                name
            }
            .to_owned();
            let content_type = field
                .content_type()
                .unwrap_or("application/octet-stream")
                .to_owned();
            file = Some((field.bytes().await?.to_vec(), original_name, content_type));
        }
        let (bytes, original_name, content_type) =
            athletica_core::ensure_some!(file, "NO_FILE", FILE_NOT_IN_REQUEST.get(ctx.lang));
        let stored = uploads::stored_upload(
            &*self.storage,
            ctx.org_id,
            bytes,
            original_name,
            content_type,
            ctx.lang,
        )
        .await?;
        let mut tx = self.db.begin().await?;
        stored
            .record(&mut tx, UploadAuthor::Employee(ctx.user_id))
            .await?;
        let response = UploadResponse {
            id: stored.id,
            url: self.storage.presigned_get_url(&stored.object_key).await?,
            original_name: stored.original_name,
            content_type: stored.content_type,
            size_bytes: stored.size_bytes,
        };
        let snapshot = serde_json::to_value(&response).map_err(anyhow::Error::from)?;
        audit::log(
            &ctx,
            &mut tx,
            AuditAction::Create,
            "upload",
            response.id,
            Some(snapshot),
        )
        .await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn info(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        id: UploadId,
    ) -> Result<UploadResponse, AppError> {
        call.response_headers
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        let upload = read::uploads::upload_by_id(&ctx, &mut *self.db.acquire().await?, id).await?;
        let upload = athletica_core::ensure_some!(
            upload,
            "UPLOAD_NOT_FOUND",
            UPLOAD_NOT_FOUND.get(ctx.lang)
        );
        Ok(UploadResponse {
            id: upload.id,
            url: self.storage.presigned_get_url(&upload.object_key).await?,
            original_name: upload.original_name,
            content_type: upload.content_type,
            size_bytes: upload.size_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::ClientAccountCtx;
    use athletica_core::ids::OrgId;
    use athletica_core::testing::{TestDb, employee_ctx};
    use axum::body::Body;
    use axum::http::request::Parts;
    use axum::http::{HeaderMap, Method, Request, StatusCode};
    use serde_json::{Value, json};
    use sqlx::PgPool;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::{Config, StorageConfig};

    /// Бакет тестов: свой, чтобы не трогать файлы `athletica-crm` разработчика.
    const TEST_BUCKET: &str = "athletica-rs-test";

    /// Резолвер с готовым контекстом сотрудника.
    struct Fixed(EmployeeCtx);

    impl AuthResolver for Fixed {
        async fn employee(&self, _: &Parts) -> Result<EmployeeCtx, AppError> {
            Ok(self.0.clone())
        }

        async fn client_account(&self, _: &Parts) -> Result<ClientAccountCtx, AppError> {
            Err(AppError::Unauthorized)
        }
    }

    /// Хранилище из `TEST_STORAGE_URL` (`http://ключ:секрет@127.0.0.1:9000` — RustFS из `dev/` compose или
    /// service-контейнер CI); `None` — переменной нет, тест с хранилищем пропускается.
    fn test_storage() -> Option<StorageConfig> {
        let url: reqwest::Url = std::env::var("TEST_STORAGE_URL").ok()?.parse().unwrap();
        let endpoint = format!(
            "{}://{}:{}",
            url.scheme(),
            url.host_str().unwrap(),
            url.port_or_known_default().unwrap()
        );
        Some(StorageConfig {
            public_endpoint: endpoint.clone(),
            endpoint,
            access_key: url.username().into(),
            secret_key: url.password().unwrap().into(),
            bucket: TEST_BUCKET.into(),
        })
    }

    /// Хранилище по несуществующему адресу: для тестов, где до него дело не доходит (не `localhost:9000` —
    /// там RustFS разработчика).
    fn offline_storage() -> StorageConfig {
        StorageConfig {
            endpoint: "http://storage.unreachable.invalid".into(),
            public_endpoint: "http://storage.unreachable.invalid".into(),
            access_key: "access".into(),
            secret_key: "secret".into(),
            bucket: TEST_BUCKET.into(),
        }
    }

    fn state(db: PgPool, storage: StorageConfig) -> Arc<AppState> {
        let mut state = AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap();
        state.storage = Arc::new(crate::storage::S3Storage::new(&storage).unwrap());
        Arc::new(state)
    }

    fn lazy_pool() -> PgPool {
        PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap()
    }

    /// Запрос загрузки: части формы — заголовки части и содержимое.
    fn upload_request(parts: &[(&str, &[u8])]) -> Request<Body> {
        let mut body = Vec::new();
        for (headers, content) in parts {
            body.extend(format!("--B\r\n{headers}\r\n\r\n").as_bytes());
            body.extend(*content);
            body.extend(b"\r\n");
        }
        body.extend(b"--B--\r\n");
        Request::post("/api/upload")
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=B")
            .body(Body::from(body))
            .unwrap()
    }

    async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Value) {
        let response = app.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        (
            parts.status,
            parts.headers,
            serde_json::from_slice(&body).unwrap(),
        )
    }

    fn info_request(id: &Value) -> Request<Body> {
        Request::get(format!("/api/upload/info?id={}", id.as_str().unwrap()))
            .body(Body::empty())
            .unwrap()
    }

    fn error(code: &str, message: &str) -> (StatusCode, Value) {
        (
            StatusCode::BAD_REQUEST,
            json!({ "code": code, "message": message, "fields": null }),
        )
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        let app = crate::app(state(lazy_pool(), offline_storage()));
        for (method, path) in [
            (Method::POST, "/api/upload"),
            (Method::GET, "/api/upload/info"),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let status = app.clone().oneshot(request).await.unwrap().status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        }
    }

    #[tokio::test]
    async fn form_without_file_or_with_empty_file_is_rejected() {
        let app = router(
            state(lazy_pool(), offline_storage()),
            Arc::new(Fixed(employee_ctx(OrgId::generate()))),
        );
        let field = (
            "Content-Disposition: form-data; name=\"file\"",
            &b"text"[..],
        );
        let (status, _, body) = send(&app, upload_request(&[field])).await;
        assert_eq!((status, body), error("NO_FILE", "Файл не найден в запросе"));

        let empty = (
            "Content-Disposition: form-data; name=\"file\"; filename=\"a.png\"",
            &b""[..],
        );
        let (status, _, body) = send(&app, upload_request(&[empty])).await;
        assert_eq!(
            (status, body),
            error("EMPTY_FILE", "Файл не может быть пустым")
        );

        let (status, _, body) = send(
            &app,
            Request::post("/api/upload")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::BAD_REQUEST, &json!("INVALID_REQUEST"))
        );
    }

    #[tokio::test]
    async fn body_over_limit_is_invalid_request() {
        let app = router(
            state(lazy_pool(), offline_storage()),
            Arc::new(Fixed(employee_ctx(OrgId::generate()))),
        );
        let big = vec![b'x'; MAX_UPLOAD_BODY_BYTES];
        let part = (
            "Content-Disposition: form-data; name=\"file\"; filename=\"big.bin\"",
            big.as_slice(),
        );
        let (status, _, body) = send(&app, upload_request(&[part])).await;
        assert_eq!(
            (status, &body["code"]),
            (StatusCode::BAD_REQUEST, &json!("INVALID_REQUEST"))
        );
    }

    #[tokio::test]
    async fn uploaded_file_is_recorded_audited_and_served_by_signed_url() {
        let Some(storage) = test_storage() else {
            eprintln!("TEST_STORAGE_URL не задан: тест хранилища пропущен");
            return;
        };
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let state = state(db.pool.clone(), storage);
        state.storage.ensure_bucket().await.unwrap();
        let app = router(state.clone(), Arc::new(Fixed(ctx.clone())));
        let html = b"<html><script>alert(1)</script></html>";
        let (status, _, uploaded) = send(
            &app,
            upload_request(&[
                ("Content-Disposition: form-data; name=\"note\"", &b"text"[..]),
                (
                    "Content-Disposition: form-data; name=\"file\"; filename=\"first.png\"\r\nContent-Type: image/png",
                    &b"png"[..],
                ),
                (
                    "Content-Disposition: form-data; name=\"file\"; filename=\"стр page.html\"\r\nContent-Type: text/html",
                    &html[..],
                ),
            ]),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{uploaded}");
        assert_eq!(uploaded["originalName"], "стр page.html");
        assert_eq!(uploaded["contentType"], "text/html");
        assert_eq!(uploaded["sizeBytes"], html.len());
        let id: UploadId = serde_json::from_value(uploaded["id"].clone()).unwrap();

        let (uploaded_by, object_key): (uuid::Uuid, String) = sqlx::query_as(
            "SELECT uploaded_by, object_key FROM uploads WHERE id = $1 AND org_id = $2",
        )
        .bind(id)
        .bind(ctx.org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(uploaded_by, ctx.user_id.0);
        assert_eq!(object_key, format!("{}/{id}/____page.html", ctx.org_id));
        let (action, data): (String, Value) = sqlx::query_as(
            "SELECT action_type, data FROM audit_logs WHERE entity_type = 'upload' AND entity_id = $1",
        )
        .bind(id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!((action.as_str(), &data), ("create", &uploaded));

        let served = reqwest::get(uploaded["url"].as_str().unwrap())
            .await
            .unwrap();
        assert_eq!(served.status(), reqwest::StatusCode::OK);
        assert_eq!(served.headers()["content-type"], "application/octet-stream");
        assert_eq!(
            served.headers()["content-disposition"],
            "attachment; filename=\"____page.html\""
        );
        assert_eq!(served.bytes().await.unwrap().as_ref(), html);
        assert_eq!(state.storage.get_object(&object_key).await.unwrap(), html);

        let (status, headers, info) = send(&app, info_request(&uploaded["id"])).await;
        assert_eq!(status, StatusCode::OK, "{info}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(info["originalName"], uploaded["originalName"]);
        assert_eq!(info["sizeBytes"], uploaded["sizeBytes"]);
        assert!(
            info["url"]
                .as_str()
                .unwrap()
                .contains(&format!("/{TEST_BUCKET}/{object_key}?"))
        );

        let other = router(state, Arc::new(Fixed(db.ctx().await.unwrap())));
        let (status, _, body) = send(&other, info_request(&uploaded["id"])).await;
        assert_eq!(
            (status, body),
            error("UPLOAD_NOT_FOUND", "Загрузка не найдена")
        );
    }

    #[tokio::test]
    async fn photo_opens_in_browser_and_nameless_part_defaults() {
        let Some(storage) = test_storage() else {
            eprintln!("TEST_STORAGE_URL не задан: тест хранилища пропущен");
            return;
        };
        let db = TestDb::new().await.unwrap();
        let state = state(db.pool.clone(), storage);
        state.storage.ensure_bucket().await.unwrap();
        let app = router(state, Arc::new(Fixed(db.ctx().await.unwrap())));
        // 3 МиБ — больше лимита тела axum по умолчанию (2 МБ), но в пределах nginx (11 МБ)
        let mut jpeg = vec![0; 3 << 20];
        jpeg[..3].copy_from_slice(&[0xFF, 0xD8, 0xFF]);
        let (status, _, photo) = send(
            &app,
            upload_request(&[(
                "Content-Disposition: form-data; name=\"file\"; filename=\"photo.jpg\"\r\nContent-Type: image/jpeg",
                &jpeg,
            )]),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{photo}");
        assert_eq!(photo["sizeBytes"], jpeg.len());
        let served = reqwest::get(photo["url"].as_str().unwrap()).await.unwrap();
        assert_eq!(served.status(), reqwest::StatusCode::OK);
        assert_eq!(served.headers()["content-type"], "image/jpeg");
        assert!(served.headers().get("content-disposition").is_none());

        let (status, _, nameless) = send(
            &app,
            upload_request(&[(
                "Content-Disposition: form-data; name=\"file\"; filename=\" \"",
                &b"x"[..],
            )]),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{nameless}");
        assert_eq!(nameless["originalName"], "file");
        assert_eq!(nameless["contentType"], "application/octet-stream");
    }
}
