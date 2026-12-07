//! Объектное хранилище файлов — аналог `MinioService`. Трейт — граница хранилища (design.md, D7):
//! реализация на S3 — `server::storage::S3Storage`, домен знает только ключи и байты.

use std::future::Future;
use std::pin::Pin;

use athletica_core::errors::AppError;

/// Результат операции хранилища: трейт используется как `dyn`, поэтому future — в коробке.
pub type StorageFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AppError>> + Send + 'a>>;

/// Объектное хранилище: загрузка по внутреннему адресу и подписанные ссылки на публичном.
pub trait FileStorage: Send + Sync {
    /// Создаёт бакет, если его ещё нет (`ensureBucketExists`).
    fn ensure_bucket(&self) -> StorageFuture<'_, ()>;

    /// Кладёт [bytes] по ключу [key] с типом [content_type]; [content_disposition], если есть, хранилище
    /// отдаёт вместе с объектом.
    fn put_object<'a>(
        &'a self,
        key: &'a str,
        bytes: Vec<u8>,
        content_type: &'a str,
        content_disposition: Option<&'a str>,
    ) -> StorageFuture<'a, ()>;

    /// Содержимое объекта [key] (`downloadObject`); объекта нет — сбой сервера, как у Kotlin.
    fn get_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, Vec<u8>>;

    /// Удаляет объект [key] (`deleteObject`): ассистент удаляет вложения, строки которых уже прочитаны.
    fn delete_object<'a>(&'a self, key: &'a str) -> StorageFuture<'a, ()>;

    /// Подписанная GET-ссылка на объект [key] на публичном адресе хранилища; действует час
    /// (openspec file-storage). Подписывается локально, без обращения к хранилищу.
    fn presigned_get_url<'a>(&'a self, key: &'a str) -> StorageFuture<'a, String>;
}
