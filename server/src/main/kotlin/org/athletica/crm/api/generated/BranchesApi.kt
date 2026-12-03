package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface BranchesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: BranchCreateRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun delete(call: RoutingCall, body: DeleteBranchRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): BranchListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: BranchUpdateRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.branchesRoutes(api: BranchesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/branches/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<BranchCreateRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/branches/delete") {
            val authContext = employeeJwt(call)
            val body = call.receive<DeleteBranchRequest>()
            context(authContext) { api.delete(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/branches/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/branches/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<BranchUpdateRequest>()
            context(authContext) { api.update(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
