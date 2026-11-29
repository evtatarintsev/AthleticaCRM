package org.athletica.crm.medicalcertificates

import arrow.core.raise.context.Raise
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.clientapp.ClientAppAccessStatus
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.audit.AuditEvent
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asLocalDateOrNull
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import org.athletica.crm.storage.asUuidOrNull

/** Данные медицинских справок для тестов — прямыми SQL-вставками и чтениями. */
object MedicalCertificateFixture {
    /** Включает или выключает настройку «Медицинские справки» организации [orgId]. */
    context(raise: Raise<AppError>)
    suspend fun setEnabled(orgId: OrgId, enabled: Boolean = true) {
        TestPostgres.db.sql(
            "INSERT INTO medical_certificate_settings (org_id, enabled) VALUES (:orgId, :enabled) ON CONFLICT (org_id) DO UPDATE SET enabled = EXCLUDED.enabled",
        ).bind("orgId", orgId).bind("enabled", enabled).execute()
    }

    /** Файл организации [orgId], загруженный аккаунтом кабинета [author]. */
    context(raise: Raise<AppError>)
    suspend fun upload(orgId: OrgId, author: ClientAppAccountId, name: String = "photo.jpg"): UploadId {
        val id = UploadId.new()
        TestPostgres.db.sql(
            """
            INSERT INTO uploads (id, org_id, uploaded_by_client_account, object_key, original_name, content_type, size_bytes)
            VALUES (:id, :orgId, :author, :key, :name, 'image/jpeg', 10)
            """.trimIndent(),
        ).bind("id", id).bind("orgId", orgId).bind("author", author).bind("key", "$orgId/$id/$name").bind("name", name).execute()
        return id
    }

    /** Справка клиента [clientId] в БД: срок и документ; `null` — строки нет. */
    context(raise: Raise<AppError>)
    suspend fun stored(clientId: ClientId): StoredCertificate? =
        TestPostgres.db.sql("SELECT valid_until, doc_id, pending_upload_id FROM client_medical_certificates WHERE client_id = :id")
            .bind("id", clientId)
            .firstOrNull {
                StoredCertificate(
                    it.asLocalDateOrNull("valid_until"),
                    it.asUuidOrNull("doc_id")?.let(::ClientDocId),
                    it.asUuidOrNull("pending_upload_id")?.let(::UploadId),
                )
            }

    /** Документы клиента [clientId]: файл и название. */
    context(raise: Raise<AppError>)
    suspend fun docs(clientId: ClientId): List<Pair<UploadId, String>> =
        TestPostgres.db.sql("SELECT upload_id, name FROM client_docs WHERE client_id = :id ORDER BY created_at")
            .bind("id", clientId)
            .list { UploadId(it.asUuid("upload_id")) to it.asString("name") }

    /** Статусы задач по клиенту [clientId] в порядке создания. */
    context(raise: Raise<AppError>)
    suspend fun taskStatuses(clientId: ClientId): List<String> =
        TestPostgres.db.sql("SELECT status FROM tasks WHERE client_id = :id ORDER BY created_at, id")
            .bind("id", clientId)
            .list { it.asString("status") }

    /** Организация с кабинетом и клиентом с подключённым доступом мамы; настройка справок включена, если [enabled]. */
    context(raise: Raise<AppError>)
    suspend fun cabinetClient(phone: String, enabled: Boolean = true): Triple<OrgId, ClientId, ClientAppAccountId> {
        val orgId = ClientAppFixture.org("Волна")
        val clientId = ClientAppFixture.client(orgId, phone, ClientAppAccessStatus.CONNECTED)
        val account = ClientAppFixture.account(phone)
        setEnabled(orgId, enabled)
        return Triple(orgId, clientId, account)
    }
}

/** Справка в БД. */
data class StoredCertificate(
    /** Последний день действия. */
    val validUntil: LocalDate?,
    /** Документ справки. */
    val docId: ClientDocId?,
    /** Файл на проверке. */
    val pendingUploadId: UploadId?,
)

/** Журнал действий, запоминающий события в памяти. */
class RecordingAuditLog : AuditLog {
    /** Записанные события. */
    val events = mutableListOf<AuditEvent>()

    context(tr: Transaction, raise: arrow.core.raise.Raise<AppError>)
    override suspend fun log(event: AuditEvent) {
        events += event
    }
}
