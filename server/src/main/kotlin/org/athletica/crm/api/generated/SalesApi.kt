package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface SalesApi {
    context(ctx: EmployeeRequestContext)
    suspend fun cancel(call: RoutingCall, body: CancelSaleRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun create(call: RoutingCall, body: CreateSaleRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun detail(call: RoutingCall, body: SaleRequest): SaleDetailResponse
    context(ctx: EmployeeRequestContext)
    suspend fun pay(call: RoutingCall, body: PaySaleRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun `return`(call: RoutingCall, body: ReturnSaleRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.salesRoutes(api: SalesApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/sales/cancel") {
            val authContext = employeeJwt(call)
            val body = call.receive<CancelSaleRequest>()
            context(authContext) { api.cancel(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sales/create") {
            val authContext = employeeJwt(call)
            val body = call.receive<CreateSaleRequest>()
            context(authContext) { api.create(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sales/detail") {
            val authContext = employeeJwt(call)
            val body = call.receive<SaleRequest>()
            val result = context(authContext) { api.detail(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sales/pay") {
            val authContext = employeeJwt(call)
            val body = call.receive<PaySaleRequest>()
            context(authContext) { api.pay(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/sales/return") {
            val authContext = employeeJwt(call)
            val body = call.receive<ReturnSaleRequest>()
            context(authContext) { api.`return`(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
