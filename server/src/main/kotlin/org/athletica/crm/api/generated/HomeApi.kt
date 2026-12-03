package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface HomeApi {
    context(ctx: EmployeeRequestContext)
    suspend fun todaySessions(call: RoutingCall): TodaySessionsResponse
    context(ctx: EmployeeRequestContext)
    suspend fun unclosedSessions(call: RoutingCall, limit: Int): UnclosedSessionsResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.homeRoutes(api: HomeApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/home/today-sessions") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.todaySessions(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        get("/api/home/unclosed-sessions") {
            val authContext = employeeJwt(call)
            val limit = optParam("limit", call.request.queryParameters["limit"], String::toIntOrNull) ?: 10
            val result = context(authContext) { api.unclosedSessions(call, limit) }
            call.respond(result)
        }
    }
}
