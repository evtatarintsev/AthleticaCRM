package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.SessionId

interface SessionsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateSessionRequest): SessionDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, id: SessionId): SessionDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun setEmployees(call: RoutingCall, body: SetSessionEmployeesRequest): SessionDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun cancel(call: RoutingCall, id: SessionId)
    context(ctx: EmployeeRequestContext)
    suspend fun reschedule(call: RoutingCall, id: SessionId, body: RescheduleSessionRequest): SessionDetailResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.sessionsRoutes(api: SessionsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/sessions/create") {
            val body = call.receive<CreateSessionRequest>()
            val result = context(employeeJwt(call)) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/sessions/detail") {
            val id = param("id", call.request.queryParameters["id"], { decodeJson<SessionId>(it) })
            val result = context(employeeJwt(call)) { api.detail(call, id) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/set-employees") {
            val body = call.receive<SetSessionEmployeesRequest>()
            val result = context(employeeJwt(call)) { api.setEmployees(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/{id}/cancel") {
            val id = param("id", call.parameters["id"], { decodeJson<SessionId>(it) })
            context(employeeJwt(call)) { api.cancel(call, id) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sessions/{id}/reschedule") {
            val id = param("id", call.parameters["id"], { decodeJson<SessionId>(it) })
            val body = call.receive<RescheduleSessionRequest>()
            val result = context(employeeJwt(call)) { api.reschedule(call, id, body) }
            call.respond(result)
        }
    }
}
