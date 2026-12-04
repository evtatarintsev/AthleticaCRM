package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.CustomFieldsApi
import org.athletica.crm.api.generated.models.SaveCustomFieldsRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.domain.customfields.CustomFieldDefinitions
import org.athletica.crm.storage.Database

/** Реализация [CustomFieldsApi]: определения кастомных полей организации по типу сущности. */
context(db: Database)
fun customFieldsApi(definitions: CustomFieldDefinitions): CustomFieldsApi =
    object : CustomFieldsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, entityType: String): List<CustomFieldDefinition> = db.transaction { definitions.all(entityType) }

        context(ctx: EmployeeRequestContext)
        override suspend fun save(call: RoutingCall, body: SaveCustomFieldsRequest): List<CustomFieldDefinition> =
            db.transaction {
                definitions.saveAll(body.entityType, body.fields)
                definitions.all(body.entityType)
            }
    }
