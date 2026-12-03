package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface HallsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateHallRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteHallRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): HallListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateHallRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.hallsRoutes(api: HallsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/halls/create") {
            val body = call.receive<CreateHallRequest>()
            context(employeeJwt(call)) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/halls/delete") {
            val body = call.receive<DeleteHallRequest>()
            context(employeeJwt(call)) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/halls/list") {
            val result = context(employeeJwt(call)) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/halls/update") {
            val body = call.receive<UpdateHallRequest>()
            context(employeeJwt(call)) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
