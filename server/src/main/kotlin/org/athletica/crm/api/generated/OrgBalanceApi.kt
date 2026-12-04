package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface OrgBalanceApi {
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall): OrgBalanceDetailResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.orgBalanceRoutes(api: OrgBalanceApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        get("/api/org-balance/detail") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.detail(call) }
            call.respond(result)
        }
    }
}
