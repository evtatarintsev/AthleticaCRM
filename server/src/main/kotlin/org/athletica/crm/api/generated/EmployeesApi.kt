package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.EmployeeId

interface EmployeesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun block(call: RoutingCall, body: BlockEmployeeRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateEmployeeRequest): EmployeeListItem
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, id: EmployeeId): EmployeeDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): EmployeeListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun sendAccess(call: RoutingCall, body: SendEmployeeAccessRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun sessions(call: RoutingCall, employeeId: EmployeeId): SessionListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun sessionsTerminate(call: RoutingCall, body: TerminateEmployeeSessionRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun unblock(call: RoutingCall, body: UnblockEmployeeRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateEmployeeRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.employeesRoutes(api: EmployeesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/employees/block") {
            val body = call.receive<BlockEmployeeRequest>()
            context(employeeJwt(call)) { api.block(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/create") {
            val body = call.receive<CreateEmployeeRequest>()
            val result = context(employeeJwt(call)) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/detail") {
            val id = param("id", call.request.queryParameters["id"], { decodeJson<EmployeeId>(it) })
            val result = context(employeeJwt(call)) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/list") {
            val result = context(employeeJwt(call)) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/send-access") {
            val body = call.receive<SendEmployeeAccessRequest>()
            context(employeeJwt(call)) { api.sendAccess(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/sessions") {
            val employeeId = param("employeeId", call.request.queryParameters["employeeId"], { decodeJson<EmployeeId>(it) })
            val result = context(employeeJwt(call)) { api.sessions(call, employeeId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/sessions/terminate") {
            val body = call.receive<TerminateEmployeeSessionRequest>()
            context(employeeJwt(call)) { api.sessionsTerminate(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/unblock") {
            val body = call.receive<UnblockEmployeeRequest>()
            context(employeeJwt(call)) { api.unblock(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/update") {
            val body = call.receive<UpdateEmployeeRequest>()
            context(employeeJwt(call)) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
