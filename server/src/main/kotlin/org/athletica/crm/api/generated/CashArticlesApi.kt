package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface CashArticlesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun list(call: RoutingCall): CashArticlesResponse
    context(ctx: EmployeeRequestContext)
    suspend fun archive(call: RoutingCall, body: ArchiveCashArticleRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun save(call: RoutingCall, body: SaveCashArticleRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.cashArticlesRoutes(api: CashArticlesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-articles") {
            val authContext = employeeJwt(call)
            val result = context(authContext) { api.list(call) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-articles/archive") {
            val authContext = employeeJwt(call)
            val body = call.receive<ArchiveCashArticleRequest>()
            context(authContext) { api.archive(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-articles/save") {
            val authContext = employeeJwt(call)
            val body = call.receive<SaveCashArticleRequest>()
            context(authContext) { api.save(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
