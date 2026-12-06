package org.athletica.crm.domain.clients

import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Gender
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.customfields.CustomFieldValues
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.entityids.toClientDocId
import org.athletica.crm.core.entityids.toClientId
import org.athletica.crm.core.entityids.toGroupId
import org.athletica.crm.core.entityids.toLeadSourceId
import org.athletica.crm.core.entityids.toUploadId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.domain.customfields.CLIENT_CUSTOM_FIELD_ENTITY_TYPE
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.domain.customfields.DbCustomFieldDefinitions
import org.athletica.crm.domain.leadSource.leadSourceInOrg
import org.athletica.crm.domain.uploads.uploadInOrg
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asLocalDateOrNull
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid
import org.athletica.crm.storage.asUuidOrNull
import kotlin.time.Instant

class DbClients(private val definitions: CustomFieldDefinitions = DbCustomFieldDefinitions()) : Clients {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun byId(id: ClientId): Client {
        val scalar =
            tr
                .sql(
                    """
                    SELECT id, name, created_at, avatar_id, birthday, gender, lead_source_id, custom_fields, state
                    FROM clients
                    WHERE id = :id AND org_id = :orgId
                    """.trimIndent(),
                )
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .firstOrNull { row -> row.toScalarClient() }
                ?: throw CommonDomainError("CLIENT_NOT_FOUND", Messages.ClientNotFound.localize())

        val groups =
            tr
                .sql(
                    """
                    SELECT g.id, g.name
                    FROM enrollments e
                    JOIN groups g ON g.id = e.group_id
                    WHERE e.client_id = :clientId AND e.left_at IS NULL
                    """.trimIndent(),
                )
                .bind("clientId", id)
                .list { row ->
                    ClientGroup(
                        id = row.asUuid("id").toGroupId(),
                        name = row.asString("name"),
                    )
                }

        val docs =
            tr
                .sql(
                    """
                    SELECT id, upload_id, name, created_at
                    FROM client_docs
                    WHERE client_id = :clientId
                    ORDER BY created_at DESC
                    """.trimIndent(),
                )
                .bind("clientId", id)
                .list { row -> row.toClientDoc() }

        return scalar.toClient(groups, docs)
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun new(
        id: ClientId,
        name: NonBlankName,
        avatarId: UploadId?,
        birthday: LocalDate?,
        gender: Gender,
        leadSourceId: LeadSourceId?,
        customFields: List<CustomFieldValue>,
    ): ActiveClient {
        avatarId?.let { ensure(uploadInOrg(ctx.orgId, it)) { CommonDomainError("UPLOAD_NOT_FOUND", Messages.UploadNotFound.localize()) } }
        leadSourceId?.let { ensure(leadSourceInOrg(ctx.orgId, it)) { CommonDomainError("LEAD_SOURCE_NOT_FOUND", Messages.LeadSourceNotFound.localize()) } }
        val validatedFields = CustomFieldValues(definitions.all(CLIENT_CUSTOM_FIELD_ENTITY_TYPE)).forCreation(customFields)
        val createdAt =
            tr
                .sql(
                    """
                    INSERT INTO clients (id, org_id, name, avatar_id, birthday, gender, lead_source_id, custom_fields)
                    VALUES (:id, :orgId, :name, :avatarId, :birthday, :gender::gender, :leadSourceId, :customFields::jsonb)
                    RETURNING created_at
                    """.trimIndent(),
                )
                .bind("id", id)
                .bind("orgId", ctx.orgId)
                .bind("name", name.value)
                .bind("avatarId", avatarId)
                .bind("birthday", birthday)
                .bind("gender", gender.name)
                .bind("leadSourceId", leadSourceId)
                .bind("customFields", Json.encodeToString(validatedFields))
                .onViolation("clients_avatar_id_fkey") { CommonDomainError("UPLOAD_NOT_FOUND", Messages.UploadNotFound.localize()) }
                .onViolation("clients_pkey") { CommonDomainError("CLIENT_ALREADY_EXISTS", Messages.ClientAlreadyExists.localize()) }
                .onViolation("clients_lead_source_id_fkey") { CommonDomainError("LEAD_SOURCE_NOT_FOUND", Messages.LeadSourceNotFound.localize()) }
                .firstOrNull { row -> row.asInstant("created_at") }
                ?: throw CommonDomainError("CLIENT_ALREADY_EXISTS", Messages.ClientAlreadyExists.localize())

        return DbActiveClient(
            id = id,
            name = name.value,
            createdAt = createdAt,
            avatarId = avatarId,
            birthday = birthday,
            gender = gender,
            groups = emptyList(),
            docs = emptyList(),
            leadSourceId = leadSourceId,
            customFields = validatedFields,
            orgId = ctx.orgId,
            definitions = definitions,
            loadedDocNames = emptyMap(),
        )
    }

    /** Скалярные поля строки клиента без связанных коллекций (группы, документы). */
    private data class ScalarClient(
        val id: ClientId,
        val name: String,
        val createdAt: Instant,
        val avatarId: UploadId?,
        val birthday: LocalDate?,
        val gender: Gender,
        val leadSourceId: LeadSourceId?,
        val customFields: List<CustomFieldValue>,
        val archived: Boolean,
    )

    /** Собирает доменного клиента нужного состояния из скаляров и связанных коллекций. */
    context(ctx: EmployeeRequestContext)
    private fun ScalarClient.toClient(groups: List<ClientGroup>, docs: List<ClientDoc>): Client =
        if (archived) {
            DbArchivedClient(id, name, createdAt, avatarId, birthday, gender, groups, docs, leadSourceId, customFields)
        } else {
            DbActiveClient(id, name, createdAt, avatarId, birthday, gender, groups, docs, leadSourceId, customFields, ctx.orgId, definitions, docs.associate { it.id to it.name })
        }

    private fun io.r2dbc.spi.Row.toScalarClient(): ScalarClient =
        ScalarClient(
            id = asUuid("id").toClientId(),
            name = asString("name"),
            createdAt = asInstant("created_at"),
            avatarId = asUuidOrNull("avatar_id")?.toUploadId(),
            birthday = asLocalDateOrNull("birthday"),
            gender = Gender.valueOf(asString("gender")),
            leadSourceId = asUuidOrNull("lead_source_id")?.toLeadSourceId(),
            customFields = Json.decodeFromString(asString("custom_fields")),
            archived = asString("state") == "ARCHIVED",
        )

    private fun io.r2dbc.spi.Row.toClientDoc(): ClientDoc =
        ClientDoc(
            id = asUuid("id").toClientDocId(),
            uploadId = asUuid("upload_id").toUploadId(),
            name = ClientDocName.fromDb(asString("name")),
            createdAt = asInstant("created_at"),
        )
}

/**
 * Есть ли клиент [id] в организации [orgId]. Внешний ключ на `clients` организацию не видит, поэтому
 * команды, принимающие идентификатор клиента от клиента API, проверяют его этим запросом в своей транзакции.
 */
context(tr: Transaction)
internal suspend fun clientInOrg(
    orgId: OrgId,
    id: ClientId,
): Boolean =
    tr.sql("SELECT 1 FROM clients WHERE id = :id AND org_id = :orgId")
        .bind("id", id)
        .bind("orgId", orgId)
        .firstOrNull { 1 } != null
