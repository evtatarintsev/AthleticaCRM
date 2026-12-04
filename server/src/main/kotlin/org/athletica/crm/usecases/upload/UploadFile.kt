package org.athletica.crm.usecases.upload

import kotlinx.serialization.json.Json
import org.athletica.crm.api.generated.models.UploadResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.audit.logCreate
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.storage.Transaction

/**
 * Загружает файл сотрудника в MinIO и сохраняет метаданные в таблице uploads.
 * Возвращает [UploadResponse] с presigned URL для доступа к файлу.
 */
context(db: Database, minioService: MinioService, ctx: EmployeeRequestContext, audit: AuditLog)
suspend fun uploadFile(
    bytes: ByteArray,
    originalName: String,
    contentType: String,
): UploadResponse {
    val stored = storedUpload(ctx.orgId, bytes, originalName, contentType, ctx.lang)
    return db.transaction {
        stored.record(UploadAuthor.Employee(ctx.userId))
        stored.toResponse(minioService).also { audit.logCreate(it) }
    }
}

/** Автор загрузки: сотрудник CRM или аккаунт кабинета клиента. */
sealed interface UploadAuthor {
    /** Файл загрузил пользователь CRM [userId]. */
    data class Employee(val userId: UserId) : UploadAuthor

    /** Файл загрузил аккаунт кабинета клиента [accountId]. */
    data class ClientAccount(val accountId: ClientAppAccountId) : UploadAuthor
}

/** Файл, уже сохранённый в объектном хранилище, но ещё не записанный в `uploads`. */
data class StoredUpload(
    /** Идентификатор будущей загрузки. */
    val id: UploadId,
    /** Организация файла. */
    val orgId: OrgId,
    /** Ключ объекта в хранилище. */
    val objectKey: String,
    /** Исходное имя файла. */
    val originalName: String,
    /** MIME-тип содержимого. */
    val contentType: String,
    /** Размер в байтах. */
    val sizeBytes: Long,
) {
    /** Записывает метаданные файла в `uploads` с автором [author]. */
    context(tr: Transaction)
    suspend fun record(author: UploadAuthor) {
        tr.sql(
            """
            INSERT INTO uploads (id, org_id, uploaded_by, uploaded_by_client_account, object_key, original_name, content_type, size_bytes)
            VALUES (:id, :orgId, :uploadedBy, :uploadedByAccount, :objectKey, :originalName, :contentType, :sizeBytes)
            """.trimIndent(),
        ).bind("id", id)
            .bind("orgId", orgId)
            .bind("uploadedBy", (author as? UploadAuthor.Employee)?.userId)
            .bind("uploadedByAccount", (author as? UploadAuthor.ClientAccount)?.accountId)
            .bind("objectKey", objectKey)
            .bind("originalName", originalName)
            .bind("contentType", contentType)
            .bind("sizeBytes", sizeBytes)
            .execute()
    }

    /** Ответ с подписанной ссылкой на файл. */
    suspend fun toResponse(minioService: MinioService) = UploadResponse(id, minioService.presignedGetUrl(objectKey), originalName, contentType, sizeBytes)
}

/**
 * Сохраняет [bytes] файла организации [orgId] в объектном хранилище. Пустой файл — `EMPTY_FILE`
 * на языке [lang]. Метаданные записывает [StoredUpload.record].
 * Файл, тип [contentType] которого браузер мог бы исполнить (не из [INLINE_CONTENT_TYPES]), хранилище отдаёт
 * на скачивание: как `application/octet-stream` с `Content-Disposition: attachment`. В `uploads` остаётся объявленный тип.
 */
context(minioService: MinioService)
suspend fun storedUpload(
    orgId: OrgId,
    bytes: ByteArray,
    originalName: String,
    contentType: String,
    lang: Lang,
): StoredUpload {
    if (bytes.isEmpty()) {
        throw CommonDomainError("EMPTY_FILE", Messages.EmptyFile.localize(lang))
    }
    val uploadId = UploadId.new()
    val sanitizedName = originalName.replace(Regex("[^a-zA-Z0-9._\\-]"), "_")
    val objectKey = "${orgId.value}/$uploadId/$sanitizedName"
    val inline = contentType.substringBefore(';').trim().lowercase().let { it in INLINE_CONTENT_TYPES || it.startsWith("audio/") }
    minioService.uploadObject(
        key = objectKey,
        stream = bytes.inputStream(),
        size = bytes.size.toLong(),
        contentType = if (inline) contentType else "application/octet-stream",
        headers = if (inline) emptyMap() else mapOf("Content-Disposition" to "attachment; filename=\"$sanitizedName\""),
    )
    return StoredUpload(uploadId, orgId, objectKey, originalName, contentType, bytes.size.toLong())
}

/**
 * Типы, которые браузер показывает по ссылке на файл (openspec file-storage): растровые изображения, PDF и видео;
 * плюс любой `audio/`. Остальные — HTML, SVG, XML, JavaScript, неизвестные — только скачиваются.
 */
private val INLINE_CONTENT_TYPES =
    setOf(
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
    )

/** Логирует загрузку файла: тип сущности `"upload"`, данные — JSON-снапшот [result]. */
context(ctx: EmployeeRequestContext, tr: Transaction)
suspend fun AuditLog.logCreate(result: UploadResponse) = logCreate("upload", result.id, Json.encodeToString(result))
