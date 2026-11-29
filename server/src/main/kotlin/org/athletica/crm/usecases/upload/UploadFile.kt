package org.athletica.crm.usecases.upload

import arrow.core.raise.context.Raise
import arrow.core.raise.context.raise
import kotlinx.serialization.json.Json
import org.athletica.crm.api.schemas.upload.UploadResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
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
context(db: Database, minioService: MinioService, ctx: EmployeeRequestContext, audit: AuditLog, raise: Raise<AppError>)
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
    context(tr: Transaction, raise: Raise<AppError>)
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
 */
context(minioService: MinioService, raise: Raise<AppError>)
suspend fun storedUpload(
    orgId: OrgId,
    bytes: ByteArray,
    originalName: String,
    contentType: String,
    lang: Lang,
): StoredUpload {
    if (bytes.isEmpty()) {
        raise(CommonDomainError("EMPTY_FILE", Messages.EmptyFile.localize(lang)))
    }
    val uploadId = UploadId.new()
    val sanitizedName = originalName.replace(Regex("[^a-zA-Z0-9._\\-]"), "_")
    val objectKey = "${orgId.value}/$uploadId/$sanitizedName"
    minioService.uploadObject(
        key = objectKey,
        stream = bytes.inputStream(),
        size = bytes.size.toLong(),
        contentType = contentType,
    )
    return StoredUpload(uploadId, orgId, objectKey, originalName, contentType, bytes.size.toLong())
}

/** Логирует загрузку файла: тип сущности `"upload"`, данные — JSON-снапшот [result]. */
context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
suspend fun AuditLog.logCreate(result: UploadResponse) = logCreate("upload", result.id, Json.encodeToString(result))
