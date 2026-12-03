package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface PaymentsApi {
    context(ctx: EmployeeRequestContext)
    suspend fun initiate(call: RoutingCall, body: InitiatePaymentRequest): PaymentUrlResponse
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.paymentsRoutes(api: PaymentsApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/payments/initiate") {
            val authContext = employeeJwt(call)
            val body = call.receive<InitiatePaymentRequest>()
            val result = context(authContext) { api.initiate(call, body) }
            call.respond(result)
        }
    }
}
