package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface ScheduleApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall, body: ScheduleListRequest): ScheduleListResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.scheduleRoutes(api: ScheduleApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/schedule/list") {
            val authContext = employeeJwt(call)
            val body = call.receive<ScheduleListRequest>()
            val result = context(authContext) { api.list(call, body) }
            call.respond(result)
        }
    }
}
