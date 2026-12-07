//! S3-хранилище файлов на `object_store` — реализация [`FileStorage`], аналог `MinioService`
//! (выбор библиотеки — README, «Хранилище файлов»).
//!
//! Два клиента, как у Kotlin: внутренний загружает файлы по адресу внутренней сети (`STORAGE_ENDPOINT`),
//! публичный только подписывает ссылки (`STORAGE_PUBLIC_ENDPOINT`): подпись считается с публичным хостом,
//! поэтому браузер скачивает файл напрямую. Подпись локальная — сервер не ходит на публичный адрес и не
//! обязан доверять его сертификату.

use std::time::Duration;

use anyhow::Context;
use athletica_core::errors::AppError;
use domain::storage::{FileStorage, StorageFuture};
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path;
use object_store::signer::{Method, Signer};
use object_store::{Attribute, Attributes, ObjectStore, ObjectStoreExt, PutOptions, PutPayload};
use reqwest::StatusCode;

use crate::config::StorageConfig;

/// Срок подписанной ссылки: час, как `presignedGetUrl` по умолчанию (openspec file-storage).
const PRESIGNED_URL_TTL: Duration = Duration::from_secs(3600);

/// Регион подписи: S3-совместимому хранилищу он безразличен, Kotlin задаёт тот же.
const REGION: &str = "us-east-1";

/// Хранилище на S3 API (RustFS).
#[derive(Debug)]
pub struct S3Storage {
    /// Клиент внутреннего адреса: загрузка и бакет.
    internal: AmazonS3,
    /// Клиент публичного адреса: только подпись ссылок.
    public: AmazonS3,
    /// HTTP-клиент для запросов к бакету, которых нет в `object_store`.
    http: reqwest::Client,
}

impl S3Storage {
    /// Клиенты по настройкам [config]; сетевых запросов не делает.
    pub fn new(config: &StorageConfig) -> anyhow::Result<Self> {
        let client = |endpoint: &str| {
            AmazonS3Builder::new()
                .with_endpoint(endpoint)
                .with_bucket_name(&config.bucket)
                .with_access_key_id(&config.access_key)
                .with_secret_access_key(&config.secret_key)
                .with_region(REGION)
                .with_allow_http(true)
                .build()
                .with_context(|| format!("хранилище {endpoint}"))
        };
        Ok(Self {
            internal: client(&config.endpoint)?,
            public: client(&config.public_endpoint)?,
            http: reqwest::Client::new(),
        })
    }

    /// Ответ хранилища на подписанный запрос [method] к самому бакету — `HeadBucket`, `CreateBucket`.
    async fn bucket_request(&self, method: Method) -> anyhow::Result<StatusCode> {
        let url = self
            .internal
            .signed_url(method.clone(), &Path::default(), Duration::from_secs(60))
            .await?;
        Ok(self.http.request(method, url).send().await?.status())
    }
}

/// Путь объекта [key] как есть: `Path::parse` не перекодирует сегменты, поэтому ключ в хранилище совпадает с
/// ключом в `uploads`, по которому ссылку подписывает и Kotlin; негодный ключ — ошибка, а не другой объект.
fn object_path(key: &str) -> Result<Path, AppError> {
    Path::parse(key).map_err(|err| AppError::Internal(err.into()))
}

/// Ошибка `object_store` — сбой сервера (500).
fn internal(err: object_store::Error) -> AppError {
    AppError::Internal(err.into())
}

impl FileStorage for S3Storage {
    fn ensure_bucket(&self) -> StorageFuture<'_, ()> {
        Box::pin(async move {
            let exists = self.bucket_request(Method::HEAD).await?;
            if exists == StatusCode::NOT_FOUND {
                let created = self.bucket_request(Method::PUT).await?;
                if !created.is_success() {
                    return Err(anyhow::anyhow!("бакет не создан: {created}").into());
                }
            } else if !exists.is_success() {
                return Err(anyhow::anyhow!("бакет недоступен: {exists}").into());
            }
            Ok(())
        })
    }

    fn put_object<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        content_type: &'a str,
        content_disposition: Option<&'a str>,
    ) -> StorageFuture<'a, ()> {
        Box::pin(async move {
            let mut attributes = Attributes::new();
            attributes.insert(Attribute::ContentType, content_type.to_owned().into());
            if let Some(disposition) = content_disposition {
                attributes.insert(Attribute::ContentDisposition, disposition.to_owned().into());
            }
            let options = PutOptions {
                attributes,
                ..PutOptions::default()
            };
            self.internal
                .put_opts(&object_path(key)?, PutPayload::from(bytes), options)
                .await
                .map_err(internal)?;
            Ok(())
        })
    }

    fn get_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let object = self
                .internal
                .get(&object_path(key)?)
                .await
                .map_err(internal)?;
            Ok(object.bytes().await.map_err(internal)?.to_vec())
        })
    }

    fn delete_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, ()> {
        Box::pin(async move {
            self.internal
                .delete(&object_path(key)?)
                .await
                .map_err(internal)
        })
    }

    fn presigned_get_url<'a>(&'a self, key: &'a str) -> StorageFuture<'a, String> {
        Box::pin(async move {
            let url = self
                .public
                .signed_url(Method::GET, &object_path(key)?, PRESIGNED_URL_TTL)
                .await
                .map_err(internal)?;
            Ok(url.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unreachable() -> StorageConfig {
        StorageConfig {
            endpoint: "https://internal.unreachable.invalid".into(),
            public_endpoint: "https://minio.unreachable.invalid".into(),
            access_key: "access".into(),
            secret_key: "secret".into(),
            bucket: "bucket".into(),
        }
    }

    #[tokio::test]
    async fn presigned_url_is_signed_locally_on_public_endpoint() {
        let storage = S3Storage::new(&unreachable()).unwrap();

        let url = storage
            .presigned_get_url("org/upload/file.png")
            .await
            .unwrap();

        assert!(
            url.starts_with(
                "https://minio.unreachable.invalid/bucket/org/upload/file.png?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=access%2F"
            ),
            "{url}"
        );
        assert!(
            url.contains("%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date="),
            "{url}"
        );
        assert!(
            url.contains("&X-Amz-Expires=3600&X-Amz-SignedHeaders=host&X-Amz-Signature="),
            "{url}"
        );
    }

    #[tokio::test]
    async fn key_with_dot_segment_is_an_error() {
        let storage = S3Storage::new(&unreachable()).unwrap();
        assert!(storage.presigned_get_url("org/upload/..").await.is_err());
    }
}
