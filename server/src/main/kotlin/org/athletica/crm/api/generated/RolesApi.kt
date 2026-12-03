package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface RolesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): RoleListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateRoleRequest): RoleItem
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: UpdateRoleRequest): RoleItem
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.rolesRoutes(api: RolesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/employees/roles") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/roles/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateRoleRequest>()
            val result = context(authContext) { api.create(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/employees/roles/update") {
            val authContext = employeeJwt(call)
            val body = call.receive<UpdateRoleRequest>()
            val result = context(authContext) { api.update(call, body) }
            call.respond(result)
        }
    }
}
