//! Метаданные загруженных файлов — аналог `read/uploads/UploadLookup.kt`.
//!
//! Проекция отдаёт строку, а не `UploadResponse`: ссылку для скачивания подписывает объектное хранилище,
//! из SQL её не получить; ответ дособирает реализация `XxxApi`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::UploadId;
use sqlx::PgConnection;

/// Метаданные загруженного файла в том виде, в каком они лежат в базе.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRow {
    /// Идентификатор загрузки.
    pub id: UploadId,
    /// Ключ объекта в хранилище; по нему подписывается ссылка.
    pub object_key: String,
    /// Исходное имя файла.
    pub original_name: String,
    /// MIME-тип содержимого.
    pub content_type: String,
    /// Размер файла в байтах.
    pub size_bytes: i64,
}

/// Метаданные файла [id], если он есть в организации сотрудника [ctx].
pub async fn upload_by_id(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: UploadId,
) -> Result<Option<UploadRow>, AppError> {
    let row: Option<(String, String, String, i64)> = sqlx::query_as(
        "SELECT object_key, original_name, content_type, size_bytes
         FROM uploads
         WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(conn)
    .await?;
    Ok(row.map(
        |(object_key, original_name, content_type, size_bytes)| UploadRow {
            id,
            object_key,
            original_name,
            content_type,
            size_bytes,
        },
    ))
}

#[cfg(test)]
mod tests {
    use athletica_core::testing::TestDb;

    use super::*;

    #[tokio::test]
    async fn upload_is_visible_only_in_its_organization() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let other = db.ctx().await.unwrap();
        let id = UploadId::generate();
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, 'k/e/y.png', 'y.png', 'image/png', 42)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(ctx.user_id)
        .execute(&db.pool)
        .await
        .unwrap();
        let mut conn = db.pool.acquire().await.unwrap();

        assert_eq!(
            upload_by_id(&ctx, &mut conn, id).await.unwrap(),
            Some(UploadRow {
                id,
                object_key: "k/e/y.png".into(),
                original_name: "y.png".into(),
                content_type: "image/png".into(),
                size_bytes: 42,
            })
        );
        assert_eq!(upload_by_id(&other, &mut conn, id).await.unwrap(), None);
    }
}
