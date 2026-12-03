package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.DisciplinesApi
import org.athletica.crm.api.generated.models.CreateDisciplineRequest
import org.athletica.crm.api.generated.models.DeleteDisciplineRequest
import org.athletica.crm.api.generated.models.DisciplineDetailResponse
import org.athletica.crm.api.generated.models.DisciplineListResponse
import org.athletica.crm.api.generated.models.UpdateDisciplineRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.discipline.Disciplines
import org.athletica.crm.storage.Database

/** Реализация [DisciplinesApi]: дисциплины организации. */
context(db: Database)
fun disciplinesApi(disciplines: Disciplines): DisciplinesApi =
    object : DisciplinesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): DisciplineListResponse =
            db.transaction {
                disciplines
                    .list()
                    .map { DisciplineDetailResponse(id = it.id, name = it.name) }
                    .let { DisciplineListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateDisciplineRequest) {
            db.transaction { disciplines.new(body.id, body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateDisciplineRequest) {
            db.transaction { disciplines.byId(body.id).withNew(name = body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteDisciplineRequest) {
            db.transaction { disciplines.byIds(body.ids).forEach { it.delete() } }
        }
    }
