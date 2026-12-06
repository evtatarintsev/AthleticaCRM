package org.athletica.crm.domain.clients

import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Gender
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.customfields.CustomFieldValues
import org.athletica.crm.core.entityids.ClientDocId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.customfields.CLIENT_CUSTOM_FIELD_ENTITY_TYPE
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.leadSource.leadSourceInOrg
import org.athletica.crm.domain.uploads.uploadInOrg
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant

/**
 * R2DBC-реализация активного клиента. Все запросы фильтруются по `org_id`.
 */
internal data class DbActiveClient(
    override val id: ClientId,
    override val name: String,
    override val createdAt: Instant,
    override val avatarId: UploadId?,
    override val birthday: LocalDate?,
    override val gender: Gender,
    override val groups: List<ClientGroup>,
    override val docs: List<ClientDoc>,
    override val leadSourceId: LeadSourceId?,
    override val customFields: List<CustomFieldValue>,
    private val orgId: OrgId,
    private val definitions: CustomFieldDefinitions,
    /** Названия документов на момент загрузки; по ним [save] пишет только добавленные, удалённые и переименованные документы. */
    private val loadedDocNames: Map<ClientDocId, ClientDocName>,
) : ActiveClient {
    context(tr: Transaction)
    override suspend fun save() {
        avatarId?.let { ensure(uploadInOrg(orgId, it)) { CommonDomainError("UPLOAD_NOT_FOUND", "Файл не найден") } }
        leadSourceId?.let { ensure(leadSourceInOrg(orgId, it)) { CommonDomainError("LEAD_SOURCE_NOT_FOUND", "Источник не найден") } }
        val updated =
            tr.sql(
                """
                UPDATE clients
                SET name = :name, avatar_id = :avatarId, birthday = :birthday, gender = :gender::gender,
                    lead_source_id = :leadSourceId, custom_fields = :customFields::jsonb
                WHERE id = :id AND org_id = :orgId AND state = 'ACTIVE'
                """.trimIndent(),
            )
                .bind("name", name)
                .bind("avatarId", avatarId)
                .bind("birthday", birthday)
                .bind("gender", gender.name)
                .bind("leadSourceId", leadSourceId)
                .bind("customFields", Json.encodeToString(customFields))
                .bind("id", id)
                .bind("orgId", orgId)
                .onViolation("clients_avatar_id_fkey") { CommonDomainError("UPLOAD_NOT_FOUND", "Файл не найден") }
                .onViolation("clients_lead_source_id_fkey") { CommonDomainError("LEAD_SOURCE_NOT_FOUND", "Источник не найден") }
                .execute()
        ensure(updated == 1L) { clientArchived() }

        val currentDocIds = docs.map { it.id }.toSet()
        (loadedDocNames.keys - currentDocIds).forEach { docId ->
            tr.sql("DELETE FROM client_docs WHERE id = :id AND client_id = :clientId")
                .bind("id", docId)
                .bind("clientId", id)
                .execute()
        }

        docs.filter { it.id in loadedDocNames && loadedDocNames[it.id] != it.name }.forEach { doc ->
            tr.sql("UPDATE client_docs SET name = :name WHERE id = :id AND client_id = :clientId")
                .bind("name", doc.name.value)
                .bind("id", doc.id)
                .bind("clientId", id)
                .execute()
        }

        docs.filterNot { it.id in loadedDocNames }.forEach { doc ->
            ensure(uploadInOrg(orgId, doc.uploadId)) { CommonDomainError("UPLOAD_NOT_FOUND", "Файл не найден") }
            tr.sql(
                """
                INSERT INTO client_docs (id, client_id, org_id, upload_id, name, created_at)
                VALUES (:id, :clientId, :orgId, :uploadId, :name, :createdAt)
                """.trimIndent(),
            )
                .bind("id", doc.id)
                .bind("clientId", id)
                .bind("orgId", orgId)
                .bind("uploadId", doc.uploadId)
                .bind("name", doc.name.value)
                .bind("createdAt", doc.createdAt)
                .onViolation("client_docs_upload_id_fkey") { CommonDomainError("UPLOAD_NOT_FOUND", "Файл не найден") }
                .execute()
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun archive() {
        val updated =
            tr.sql("UPDATE clients SET state = 'ARCHIVED' WHERE id = :id AND org_id = :orgId AND state = 'ACTIVE'")
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .execute()
        ensure(updated == 1L) { clientAlreadyArchived() }
    }

    context(ctx: EmployeeRequestContext)
    override fun attachDoc(doc: ClientDoc) = copy(docs = docs + doc)

    context(ctx: EmployeeRequestContext)
    override fun deleteDoc(docId: ClientDocId) = copy(docs = docs.filterNot { it.id == docId })

    context(ctx: EmployeeRequestContext)
    override fun renameDoc(docId: ClientDocId, name: ClientDocName) =
        copy(
            docs =
                docs.map {
                    if (it.id == docId) {
                        it.copy(name = name)
                    } else {
                        it
                    }
                },
        )

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun withNew(
        newName: NonBlankName,
        newAvatarId: UploadId?,
        newBirthday: LocalDate?,
        newGender: Gender,
        newLeadSourceId: LeadSourceId?,
        newCustomFields: List<CustomFieldValue>,
    ) = copy(
        name = newName.value,
        avatarId = newAvatarId,
        birthday = newBirthday,
        gender = newGender,
        leadSourceId = newLeadSourceId,
        customFields = CustomFieldValues(definitions.all(CLIENT_CUSTOM_FIELD_ENTITY_TYPE)).forReplacement(customFields, newCustomFields),
    )
}

/**
 * R2DBC-реализация архивного клиента. Поддерживает только восстановление.
 */
internal data class DbArchivedClient(
    override val id: ClientId,
    override val name: String,
    override val createdAt: Instant,
    override val avatarId: UploadId?,
    override val birthday: LocalDate?,
    override val gender: Gender,
    override val groups: List<ClientGroup>,
    override val docs: List<ClientDoc>,
    override val leadSourceId: LeadSourceId?,
    override val customFields: List<CustomFieldValue>,
) : ArchivedClient {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun restore() {
        val updated =
            tr.sql("UPDATE clients SET state = 'ACTIVE' WHERE id = :id AND org_id = :orgId AND state = 'ARCHIVED'")
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .execute()
        ensure(updated == 1L) { clientNotArchived() }
    }
}

context(ctx: EmployeeRequestContext, tr: Transaction)
internal suspend fun ActiveClient.lockForWrite() {
    val active =
        tr.sql("SELECT 1 FROM clients WHERE id = :id AND org_id = :orgId AND state = 'ACTIVE' FOR UPDATE")
            .bind("id", id)
            .bind("orgId", ctx.orgId)
            .firstOrNull { 1 }
    ensure(active != null) { clientArchived() }
}
