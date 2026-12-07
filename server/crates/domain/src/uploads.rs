//! Загруженные файлы — аналог `usecases/upload/UploadFile.kt`: файл сначала кладётся в хранилище
//! ([`stored_upload`]), затем его метаданные пишутся в `uploads` ([`StoredUpload::record`]) в транзакции
//! вызывающего.

use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccountId, OrgId, UploadId, UserId};
use athletica_core::lang::Lang;
use athletica_core::values::kotlin_trim;
use i18n::uploads::EMPTY_FILE;
use sqlx::PgConnection;

use crate::storage::FileStorage;

/// Типы, которые браузер показывает по ссылке на файл (openspec file-storage): растровые изображения, PDF и
/// видео; плюс любой `audio/`. Остальные — HTML, SVG, XML, JavaScript, неизвестные — только скачиваются.
const INLINE_CONTENT_TYPES: [&str; 10] = [
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/heic",
    "image/heif",
    "application/pdf",
    "video/mp4",
    "video/webm",
    "video/ogg",
];

/// Автор загрузки: сотрудник CRM или аккаунт кабинета клиента.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadAuthor {
    /// Файл загрузил пользователь CRM.
    Employee(UserId),
    /// Файл загрузил аккаунт кабинета клиента.
    ClientAccount(ClientAppAccountId),
}

/// Файл, уже сохранённый в объектном хранилище, но ещё не записанный в `uploads`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredUpload {
    /// Идентификатор будущей загрузки.
    pub id: UploadId,
    /// Организация файла.
    pub org_id: OrgId,
    /// Ключ объекта в хранилище.
    pub object_key: String,
    /// Исходное имя файла.
    pub original_name: String,
    /// Объявленный MIME-тип содержимого.
    pub content_type: String,
    /// Размер в байтах.
    pub size_bytes: i64,
}

impl StoredUpload {
    /// Записывает метаданные файла в `uploads` с автором [author].
    pub async fn record(
        &self,
        tx: &mut PgConnection,
        author: UploadAuthor,
    ) -> Result<(), AppError> {
        let (employee, account) = match author {
            UploadAuthor::Employee(user) => (Some(user), None),
            UploadAuthor::ClientAccount(account) => (None, Some(account)),
        };
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, uploaded_by_client_account, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(self.id)
        .bind(self.org_id)
        .bind(employee)
        .bind(account)
        .bind(&self.object_key)
        .bind(&self.original_name)
        .bind(&self.content_type)
        .bind(self.size_bytes)
        .execute(tx)
        .await?;
        Ok(())
    }
}

/// Загружен ли файл [id] в организации [org_id]. Внешний ключ на `uploads` организацию не видит, поэтому
/// команды, принимающие идентификатор файла от клиента API, проверяют его этим запросом в своей транзакции.
pub async fn in_org(tx: &mut PgConnection, org_id: OrgId, id: UploadId) -> Result<bool, AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM uploads WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(org_id)
            .fetch_optional(tx)
            .await?;
    Ok(found.is_some())
}

/// Сохраняет [bytes] файла организации [org_id] в хранилище [storage] под ключом
/// `<организация>/<загрузка>/<имя>`. Пустой файл — `EMPTY_FILE` на языке [lang]. Файл, тип [content_type]
/// которого браузер мог бы исполнить, хранилище отдаёт на скачивание: как `application/octet-stream` с
/// `Content-Disposition: attachment`; в [`StoredUpload`] остаётся объявленный тип.
pub async fn stored_upload(
    storage: &dyn FileStorage,
    org_id: OrgId,
    bytes: Vec<u8>,
    original_name: String,
    content_type: String,
    lang: Lang,
) -> Result<StoredUpload, AppError> {
    athletica_core::ensure!(!bytes.is_empty(), "EMPTY_FILE", EMPTY_FILE.get(lang));
    let id = UploadId::generate();
    let sanitized = sanitized_name(&original_name);
    let object_key = format!("{org_id}/{id}/{sanitized}");
    let size_bytes = bytes.len() as i64;
    if is_inline(&content_type) {
        storage
            .put_object(&object_key, bytes, &content_type, None)
            .await?;
    } else {
        let disposition = format!("attachment; filename=\"{sanitized}\"");
        storage
            .put_object(
                &object_key,
                bytes,
                "application/octet-stream",
                Some(&disposition),
            )
            .await?;
    }
    Ok(StoredUpload {
        id,
        org_id,
        object_key,
        original_name,
        content_type,
        size_bytes,
    })
}

/// Имя файла для ключа объекта: всё, кроме латиницы, цифр, `.`, `_` и `-`, — `_` (по символу Unicode,
/// как `Regex("[^a-zA-Z0-9._\\-]")` Kotlin).
fn sanitized_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Показывает ли браузер файл типа [content_type] сам: тип без параметров из [`INLINE_CONTENT_TYPES`] или `audio/`.
fn is_inline(content_type: &str) -> bool {
    let essence = content_type.split(';').next().unwrap_or_default();
    let essence = kotlin_trim(essence).to_lowercase();
    INLINE_CONTENT_TYPES.contains(&essence.as_str()) || essence.starts_with("audio/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_keeps_only_safe_ascii() {
        assert_eq!(sanitized_name("photo-1_a.JPG"), "photo-1_a.JPG");
        assert_eq!(sanitized_name("фото 1.jpg"), "_____1.jpg");
        assert_eq!(sanitized_name("a😀b/c\"d.png"), "a_b_c_d.png");
    }

    #[test]
    fn executable_types_are_not_inline() {
        for inline in [
            "image/jpeg",
            "IMAGE/PNG; q=1",
            " application/pdf ",
            "audio/mpeg",
        ] {
            assert!(is_inline(inline), "{inline}");
        }
        for download in [
            "text/html",
            "image/svg+xml",
            "text/plain",
            "application/octet-stream",
            "",
        ] {
            assert!(!is_inline(download), "{download}");
        }
    }
}
