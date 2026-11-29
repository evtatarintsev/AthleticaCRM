package org.athletica.crm.read.clients

import arrow.core.raise.context.Raise
import io.r2dbc.spi.Row
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateStateSchema
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.medicalcertificates.MedicalCertificateRule
import org.athletica.crm.read.uploads.UploadRow
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asLocalDate
import org.athletica.crm.storage.asLocalDateOrNull
import org.athletica.crm.storage.asLong
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuidOrNull
import kotlin.time.Instant

/**
 * Справка клиента для карточки CRM и кабинета. Свой тип вместо схемы: ссылки на файлы подписывает
 * объектное хранилище в routes.
 */
data class MedicalCertificateRow(
    /** Состояние справки на «сегодня» организации. */
    val state: MedicalCertificateStateSchema,
    /** Файл документа текущей справки. */
    val document: UploadRow?,
    /** Файл справки на проверке. */
    val pending: UploadRow?,
)

/** Справка клиента в карточке CRM. */
interface ClientMedicalCertificateView {
    /**
     * Справка клиента [clientId] с состоянием на дату момента [now] в часовом поясе организации;
     * `null` — настройка «Медицинские справки» выключена или клиента нет.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
    suspend fun byClient(clientId: ClientId, now: Instant): MedicalCertificateRow?
}

/** [ClientMedicalCertificateView] поверх PostgreSQL. */
class DbClientMedicalCertificateView : ClientMedicalCertificateView {
    context(ctx: EmployeeRequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun byClient(clientId: ClientId, now: Instant): MedicalCertificateRow? =
        tr.sql("${MedicalCertificateSql.SELECT}\nWHERE c.id = :clientId AND c.org_id = :orgId")
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .bind("now", now)
            .firstOrNull { FoundCertificate(it.medicalCertificateRow()) }
            ?.row
}

/** Найденная строка клиента: справки может не быть, а строка есть. */
data class FoundCertificate(
    /** Справка; `null` — настройка выключена. */
    val row: MedicalCertificateRow?,
)

/** Общий для проекций справки SQL: строка клиента `c` с настройкой, справкой и файлами. */
object MedicalCertificateSql {
    /** Выборка справки клиента; «сегодня» — дата параметра `:now` в часовом поясе организации, условие на `c` добавляет проекция. */
    const val SELECT = """
        SELECT COALESCE(s.enabled, false) AS enabled, mc.valid_until, (CAST(:now AS timestamptz) AT TIME ZONE o.timezone)::date AS today,
               du.id AS d_id, du.object_key AS d_key, du.original_name AS d_name, du.content_type AS d_type, du.size_bytes AS d_size,
               pu.id AS p_id, pu.object_key AS p_key, pu.original_name AS p_name, pu.content_type AS p_type, pu.size_bytes AS p_size
        FROM clients c
        JOIN organizations o ON o.id = c.org_id
        LEFT JOIN medical_certificate_settings s ON s.org_id = c.org_id
        LEFT JOIN client_medical_certificates mc ON mc.client_id = c.id AND mc.org_id = c.org_id
        LEFT JOIN client_docs cd ON cd.id = mc.doc_id
        LEFT JOIN uploads du ON du.id = cd.upload_id
        LEFT JOIN uploads pu ON pu.id = mc.pending_upload_id
    """
}

/** Справка из строки [MedicalCertificateSql.SELECT] с состоянием на «сегодня» запроса; `null` — настройка выключена. */
fun Row.medicalCertificateRow(): MedicalCertificateRow? =
    if (asBoolean("enabled")) {
        MedicalCertificateRow(MedicalCertificateRule.state(asLocalDateOrNull("valid_until"), asLocalDate("today")), uploadRow("d"), uploadRow("p"))
    } else {
        null
    }

/** Файл из колонок с префиксом [prefix]; `null` — файла нет. */
private fun Row.uploadRow(prefix: String): UploadRow? =
    asUuidOrNull("${prefix}_id")?.let {
        UploadRow(it.toUploadId(), asString("${prefix}_key"), asString("${prefix}_name"), asString("${prefix}_type"), asLong("${prefix}_size"))
    }
