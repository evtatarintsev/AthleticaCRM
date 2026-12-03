package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface HelpApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): HelpListResponse
    context(ctx: EmployeeRequestContext)
    suspend fun article(call: RoutingCall, id: String): HelpArticleResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.helpRoutes(api: HelpApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/help/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/help/article") {
            val authContext = employeeJwt(call)
            val id = param("id", call.request.queryParameters["id"], { it })
            val result = context(authContext) { api.article(call, id) }
            call.respond(result)
        }
    }
}
