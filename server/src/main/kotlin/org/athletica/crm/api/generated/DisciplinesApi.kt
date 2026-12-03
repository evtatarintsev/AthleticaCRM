package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface DisciplinesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateDisciplineRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteDisciplineRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): DisciplineListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateDisciplineRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.disciplinesRoutes(api: DisciplinesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/disciplines/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateDisciplineRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/disciplines/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteDisciplineRequest>()
            context(authContext) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/disciplines/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/disciplines/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateDisciplineRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
