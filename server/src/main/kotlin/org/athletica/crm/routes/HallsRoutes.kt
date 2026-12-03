package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.HallsApi
import org.athletica.crm.api.generated.models.CreateHallRequest
import org.athletica.crm.api.generated.models.DeleteHallRequest
import org.athletica.crm.api.generated.models.HallDetailResponse
import org.athletica.crm.api.generated.models.HallListResponse
import org.athletica.crm.api.generated.models.UpdateHallRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.hall.Halls
import org.athletica.crm.storage.Database

/** Реализация [HallsApi]: залы организации. */
context(db: Database)
fun hallsApi(halls: Halls): HallsApi =
    object : HallsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall): HallListResponse =
            db.transaction {
                halls
                    .list()
                    .map { HallDetailResponse(id = it.id, name = it.name) }
                    .let { HallListResponse(it) }
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun create(call: RoutingCall, body: CreateHallRequest) {
            db.transaction { halls.new(body.id, body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateHallRequest) {
            db.transaction { halls.byId(body.id).withNew(name = body.name).save() }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteHallRequest) {
            db.transaction { halls.byIds(body.ids).forEach { it.delete() } }
        }
    }
