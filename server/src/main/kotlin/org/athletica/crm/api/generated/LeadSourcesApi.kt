package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface LeadSourcesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateLeadSourceRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteLeadSourceRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): LeadSourceListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateLeadSourceRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.leadSourcesRoutes(api: LeadSourcesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/lead-sources/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateLeadSourceRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/lead-sources/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteLeadSourceRequest>()
            context(authContext) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/lead-sources/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/lead-sources/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateLeadSourceRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
