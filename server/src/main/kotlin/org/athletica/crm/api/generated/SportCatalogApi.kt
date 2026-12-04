package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface SportCatalogApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): SportCatalogResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.sportCatalogRoutes(api: SportCatalogApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/sport-catalog/list") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
}
