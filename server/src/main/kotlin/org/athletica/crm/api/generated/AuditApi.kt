package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.UserId

interface AuditApi {
    context(ctx: EmployeeRequestContext)
    suspend fun log(call: RoutingCall, page: Int, pageSize: Int, actionType: String?, userId: UserId?, entityType: String?, from: String?, to: String?): AuditLogListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun logUsers(call: RoutingCall): AuditLogUsersResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.auditRoutes(api: AuditApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/audit/log") {
            val authContext = employeeJwt(call)
            val page = optParam("page", call.request.queryParameters["page"], String::toIntOrNull) ?: 0
            val pageSize = optParam("pageSize", call.request.queryParameters["pageSize"], String::toIntOrNull) ?: 50
            val actionType = optParam("actionType", call.request.queryParameters["actionType"], { it })
            val userId = optParam("userId", call.request.queryParameters["userId"], { decodeJson<UserId>(it) })
            val entityType = optParam("entityType", call.request.queryParameters["entityType"], { it })
            val from = optParam("from", call.request.queryParameters["from"], { it })
            val to = optParam("to", call.request.queryParameters["to"], { it })
            val result = context(authContext) { api.log(call, page, pageSize, actionType, userId, entityType, from, to) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/audit/log/users") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.logUsers(call) }
            call.respond(result)
        }
    }
}
