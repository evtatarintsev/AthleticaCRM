package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface UserDisplaySettingsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun get(call: RoutingCall): DisplaySettings
    context(ctx: EmployeeRequestContext)
    suspend fun update(call: RoutingCall, body: DisplaySettings): DisplaySettings
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.userDisplaySettingsRoutes(api: UserDisplaySettingsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/display-settings") {
            val result = context(employeeJwt(call)) { api.get(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/display-settings/update") {
            val body = call.receive<DisplaySettings>()
            val result = context(employeeJwt(call)) { api.update(call, body) }
            call.respond(result)
        }
    }
}
