package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.LeadSourcesApi
import org.athletica.crm.api.generated.models.CreateLeadSourceRequest
import org.athletica.crm.api.generated.models.DeleteLeadSourceRequest
import org.athletica.crm.api.generated.models.LeadSourceDetailResponse
import org.athletica.crm.api.generated.models.LeadSourceListResponse
import org.athletica.crm.api.generated.models.UpdateLeadSourceRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.leadSource.LeadSourceDescription
import org.athletica.crm.domain.leadSource.LeadSources
import org.athletica.crm.storage.Database

/** Реализация [LeadSourcesApi]: источники клиентов. */
context(db: Database)
fun leadSourcesApi(leadSources: LeadSources): LeadSourcesApi =
    object : LeadSourcesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): LeadSourceListResponse =
            db.transaction {
                leadSources
                    .list()
                    .map { LeadSourceDetailResponse(id = it.id, name = it.name, description = it.description.value) }
                    .let { LeadSourceListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateLeadSourceRequest) {
            val description = LeadSourceDescription.from(body.description)
            db.transaction { leadSources.new(body.id, body.name, description).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateLeadSourceRequest) {
            val description = LeadSourceDescription.from(body.description)
            db.transaction { leadSources.byId(body.id).withNew(name = body.name, description = description).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteLeadSourceRequest) {
            db.transaction { leadSources.byIds(body.ids).forEach { it.delete() } }
        }
    }
