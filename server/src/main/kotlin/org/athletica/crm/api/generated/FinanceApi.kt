package org.athletica.crm.api.generated

import io.ktor.http.*
import io.ktor.server.auth.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*
import org.athletica.crm.api.generated.models.*
import org.athletica.crm.core.EmployeeRequestContext

interface FinanceApi {
    context(ctx: EmployeeRequestContext)
    suspend fun advanceAdjust(call: RoutingCall, body: AdjustAdvanceRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun advancePayout(call: RoutingCall, body: PayoutAdvanceRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun advanceTopUp(call: RoutingCall, body: TopUpAdvanceRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun cashFlow(call: RoutingCall, body: CashFlowReportRequest): CashFlowReportResponse
    context(ctx: EmployeeRequestContext)
    suspend fun cashFlowExport(call: RoutingCall, body: CashFlowReportRequest): ByteArray
    context(ctx: EmployeeRequestContext)
    suspend fun clientLedger(call: RoutingCall, body: ClientLedgerRequest): ClientLedgerResponse
    context(ctx: EmployeeRequestContext)
    suspend fun clientPaymentOptions(call: RoutingCall, body: ClientLedgerRequest): ClientLedgerResponse
    context(ctx: EmployeeRequestContext)
    suspend fun expense(call: RoutingCall, body: CashOperationRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun income(call: RoutingCall, body: CashOperationRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun journal(call: RoutingCall, body: CashJournalRequest): CashJournalResponse
    context(ctx: EmployeeRequestContext)
    suspend fun journalExport(call: RoutingCall, body: CashJournalRequest): ByteArray
    context(ctx: EmployeeRequestContext)
    suspend fun operationsReverse(call: RoutingCall, body: ReverseTransactionRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun paymentsReverse(call: RoutingCall, body: ReverseTransactionRequest)
    context(ctx: EmployeeRequestContext)
    suspend fun transfer(call: RoutingCall, body: TransferCashRequest)
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.financeRoutes(api: FinanceApi, employeeJwt: suspend (RoutingCall) -> EmployeeRequestContext) {
    authenticate("EmployeeJwt") {
        post("/api/finance/advance/adjust") {
            val authContext = employeeJwt(call)
            val body = call.receive<AdjustAdvanceRequest>()
            context(authContext) { api.advanceAdjust(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/advance/payout") {
            val authContext = employeeJwt(call)
            val body = call.receive<PayoutAdvanceRequest>()
            context(authContext) { api.advancePayout(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/advance/top-up") {
            val authContext = employeeJwt(call)
            val body = call.receive<TopUpAdvanceRequest>()
            context(authContext) { api.advanceTopUp(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-flow") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashFlowReportRequest>()
            val result = context(authContext) { api.cashFlow(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-flow/export") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashFlowReportRequest>()
            val result = context(authContext) { api.cashFlowExport(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/client-ledger") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientLedgerRequest>()
            val result = context(authContext) { api.clientLedger(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/client-payment-options") {
            val authContext = employeeJwt(call)
            val body = call.receive<ClientLedgerRequest>()
            val result = context(authContext) { api.clientPaymentOptions(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/expense") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashOperationRequest>()
            context(authContext) { api.expense(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/income") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashOperationRequest>()
            context(authContext) { api.income(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/journal") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashJournalRequest>()
            val result = context(authContext) { api.journal(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/journal/export") {
            val authContext = employeeJwt(call)
            val body = call.receive<CashJournalRequest>()
            val result = context(authContext) { api.journalExport(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/operations/reverse") {
            val authContext = employeeJwt(call)
            val body = call.receive<ReverseTransactionRequest>()
            context(authContext) { api.operationsReverse(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/payments/reverse") {
            val authContext = employeeJwt(call)
            val body = call.receive<ReverseTransactionRequest>()
            context(authContext) { api.paymentsReverse(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/transfer") {
            val authContext = employeeJwt(call)
            val body = call.receive<TransferCashRequest>()
            context(authContext) { api.transfer(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
