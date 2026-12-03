package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface CashAccountsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): CashAccountBalancesResponse
    context(ctx: EmployeeRequestContext)
    suspend fun archive(call: RoutingCall, body: ArchiveCashAccountRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun save(call: RoutingCall, body: SaveCashAccountRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.cashAccountsRoutes(api: CashAccountsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-accounts") {
            val result = context(employeeJwt(call)) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-accounts/archive") {
            val body = call.receive<ArchiveCashAccountRequest>()
            context(employeeJwt(call)) { api.archive(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-accounts/save") {
            val body = call.receive<SaveCashAccountRequest>()
            context(employeeJwt(call)) { api.save(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
