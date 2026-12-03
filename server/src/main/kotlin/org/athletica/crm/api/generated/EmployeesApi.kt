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
            val authContext = employeeJwt(call)
            val body = call.receive<BlockEmployeeRequest>()
            context(authContext) { api.block(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateEmployeeRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/detail") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { decodeJson<EmployeeId>(it) })
            val result = context(authContext) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/send-access") {
            val authContext = employeeJwt(call)
            val body = call.receive<SendEmployeeAccessRequest>()
            context(authContext) { api.sendAccess(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/employees/sessions") {
            val authContext = employeeJwt(call)
            val employeeId = param("employeeId", call.request.queryParameters["employeeId"], { decodeJson<EmployeeId>(it) })
            val result = context(authContext) { api.sessions(call, employeeId) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/sessions/terminate") {
            val authContext = employeeJwt(call)
            val body = call.receive<TerminateEmployeeSessionRequest>()
            context(authContext) { api.sessionsTerminate(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/unblock") {
            val authContext = employeeJwt(call)
            val body = call.receive<UnblockEmployeeRequest>()
            context(authContext) { api.unblock(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateEmployeeRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
