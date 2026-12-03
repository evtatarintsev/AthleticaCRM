package org.athletica.crm.routes

import io.ktor.http.CacheControl
import io.ktor.http.content.PartData
import io.ktor.http.content.forEachPart
import io.ktor.server.request.receiveMultipart
import io.ktor.server.response.cacheControl
import io.ktor.server.routing.RoutingCall
import io.ktor.utils.io.toByteArray
import org.athletica.crm.api.generated.UploadsApi
import org.athletica.crm.api.generated.models.UploadResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.uploads.uploadById
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.usecases.upload.uploadFile
import kotlin.time.Duration.Companion.days

/**
 * Реализация [UploadsApi]: загрузка файла (`multipart/form-data` с полем `file`) в [minioService]
 * и сведения о загрузке с presigned URL.
 */
context(db: Database, minioService: MinioService, audit: AuditLog)
fun uploadsApi(): UploadsApi =
    object : UploadsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun info(call: RoutingCall, id: UploadId): UploadResponse {
            val cacheTTL = 7.days
            call.response.cacheControl(CacheControl.MaxAge(maxAgeSeconds = cacheTTL.inWholeSeconds.toInt()))
            val upload =
                db.transaction { uploadById(id) }
                    ?: throw CommonDomainError("UPLOAD_NOT_FOUND", Messages.UploadNotFound.localize())
            return UploadResponse(
                id = upload.id,
                url = minioService.presignedGetUrl(upload.objectKey, ttlSeconds = cacheTTL.inWholeSeconds.toInt()),
                originalName = upload.originalName,
                contentType = upload.contentType,
                sizeBytes = upload.sizeBytes,
            )
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun upload(call: RoutingCall): UploadResponse {
            var fileBytes: ByteArray? = null
            var originalName = "file"
            var contentType = "application/octet-stream"

            call.receiveMultipart().forEachPart { part ->
                if (part is PartData.FileItem) {
                    fileBytes = part.provider().toByteArray()
                    originalName = part.originalFileName?.takeIf { it.isNotBlank() } ?: "file"
                    contentType = part.contentType?.toString() ?: "application/octet-stream"
                }
                part.dispose()
            }

            val bytes = fileBytes ?: throw CommonDomainError("NO_FILE", Messages.FileNotInRequest.localize())
            return uploadFile(bytes, originalName, contentType)
        }
    }
