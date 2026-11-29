package org.athletica.crm.routes

import arrow.core.raise.context.Raise
import arrow.core.raise.context.ensure
import arrow.core.raise.context.ensureNotNull
import io.ktor.http.content.PartData
import io.ktor.http.content.forEachPart
import io.ktor.server.request.receiveMultipart
import io.ktor.server.routing.RoutingCall
import io.ktor.utils.io.readRemaining
import kotlinx.io.readByteArray
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateSchema
import org.athletica.crm.api.schemas.upload.UploadResponse
import org.athletica.crm.core.ClientProfileContexts
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.clients.MedicalCertificateRow
import org.athletica.crm.read.uploads.UploadRow
import org.athletica.crm.storage.MinioService
import kotlin.uuid.Uuid

/** Наибольший размер файла справки, загружаемого клиентом: 10 МБ. */
const val MAX_MEDICAL_CERTIFICATE_BYTES = 10L * 1024 * 1024

/** Справка ответа с подписанными ссылками на документ и файл на проверке. */
suspend fun MedicalCertificateRow.toSchema(minio: MinioService) = MedicalCertificateSchema(state, document?.toResponse(minio), pending?.toResponse(minio))

/** Файл ответа с подписанной ссылкой. */
private suspend fun UploadRow.toResponse(minio: MinioService) = UploadResponse(id, minio.presignedGetUrl(objectKey), originalName, contentType, sizeBytes)

/** Файл справки из формы кабинета: профиль клиента и проверенное содержимое. */
data class MedicalCertificateUpload(
    /** Организация профиля. */
    val orgId: OrgId,
    /** Клиент профиля. */
    val clientId: ClientId,
    /** Содержимое файла. */
    val bytes: ByteArray,
    /** Исходное имя файла. */
    val originalName: String,
    /** MIME-тип, определённый по сигнатуре файла. */
    val contentType: String,
)

/**
 * Читает multipart-форму загрузки справки: поля `orgId`, `clientId` и файл `file`. Файл читается не больше
 * [MAX_MEDICAL_CERTIFICATE_BYTES] + 1 байт; больше или не фото и не PDF по сигнатуре — `INVALID_FILE`
 * на языке [lang]. Нет поля профиля — `CLIENT_NOT_FOUND`.
 */
context(raise: Raise<AppError>)
suspend fun RoutingCall.medicalCertificateUpload(lang: Lang): MedicalCertificateUpload {
    val fields = mutableMapOf<String, String>()
    var file: Pair<String, ByteArray>? = null
    receiveMultipart().forEachPart { part ->
        when (part) {
            is PartData.FormItem -> part.name?.let { fields[it] = part.value }
            is PartData.FileItem ->
                file = (part.originalFileName?.takeIf { it.isNotBlank() } ?: "certificate") to
                    part.provider().readRemaining(MAX_MEDICAL_CERTIFICATE_BYTES + 1).readByteArray()
            else -> Unit
        }
        part.dispose()
    }
    val orgId = fields["orgId"]?.let(Uuid::parseOrNull)?.let(::OrgId)
    val clientId = fields["clientId"]?.let(Uuid::parseOrNull)?.let(::ClientId)
    ensure(orgId != null && clientId != null) { ClientProfileContexts.clientNotFound(lang) }
    val (name, bytes) = ensureNotNull(file) { invalidFile(lang) }
    ensure(bytes.size <= MAX_MEDICAL_CERTIFICATE_BYTES) { invalidFile(lang) }
    val contentType = ensureNotNull(certificateContentType(bytes)) { invalidFile(lang) }
    return MedicalCertificateUpload(orgId, clientId, bytes, name, contentType)
}

/** Ошибка `INVALID_FILE` на языке [lang]. */
private fun invalidFile(lang: Lang) = CommonDomainError("INVALID_FILE", Messages.InvalidMedicalCertificateFile.localize(lang))

/** Бренды контейнера ISO BMFF, под которыми пишутся фото HEIC/HEIF. */
private val HEIC_BRANDS = setOf("heic", "heix", "hevc", "hevx", "heim", "heis", "hevm", "hevs", "mif1", "msf1")

/** MIME-тип фото или PDF по сигнатуре [bytes]: `image/jpeg`, `image/png`, `image/heic`, `application/pdf`; иначе `null`. */
fun certificateContentType(bytes: ByteArray): String? {
    fun startsWith(vararg sig: Int) = bytes.size >= sig.size && sig.indices.all { bytes[it] == sig[it].toByte() }

    fun ascii(from: Int, to: Int) = if (bytes.size >= to) bytes.copyOfRange(from, to).decodeToString() else ""
    return when {
        startsWith(0xFF, 0xD8, 0xFF) -> "image/jpeg"
        startsWith(0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A) -> "image/png"
        startsWith(0x25, 0x50, 0x44, 0x46, 0x2D) -> "application/pdf"
        ascii(4, 8) == "ftyp" && ascii(8, 12) in HEIC_BRANDS -> "image/heic"
        else -> null
    }
}
