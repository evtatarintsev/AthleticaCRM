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
            val body = call.receive<AdjustAdvanceRequest>()
            context(employeeJwt(call)) { api.advanceAdjust(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/advance/payout") {
            val body = call.receive<PayoutAdvanceRequest>()
            context(employeeJwt(call)) { api.advancePayout(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/advance/top-up") {
            val body = call.receive<TopUpAdvanceRequest>()
            context(employeeJwt(call)) { api.advanceTopUp(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-flow") {
            val body = call.receive<CashFlowReportRequest>()
            val result = context(employeeJwt(call)) { api.cashFlow(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/cash-flow/export") {
            val body = call.receive<CashFlowReportRequest>()
            val result = context(employeeJwt(call)) { api.cashFlowExport(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/client-ledger") {
            val body = call.receive<ClientLedgerRequest>()
            val result = context(employeeJwt(call)) { api.clientLedger(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/client-payment-options") {
            val body = call.receive<ClientLedgerRequest>()
            val result = context(employeeJwt(call)) { api.clientPaymentOptions(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/expense") {
            val body = call.receive<CashOperationRequest>()
            context(employeeJwt(call)) { api.expense(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/income") {
            val body = call.receive<CashOperationRequest>()
            context(employeeJwt(call)) { api.income(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/journal") {
            val body = call.receive<CashJournalRequest>()
            val result = context(employeeJwt(call)) { api.journal(call, body) }
            call.respond(result)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/journal/export") {
            val body = call.receive<CashJournalRequest>()
            val result = context(employeeJwt(call)) { api.journalExport(call, body) }
            call.respondBytes(result, ContentType.parse("application/octet-stream"), HttpStatusCode.OK)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/operations/reverse") {
            val body = call.receive<ReverseTransactionRequest>()
            context(employeeJwt(call)) { api.operationsReverse(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/payments/reverse") {
            val body = call.receive<ReverseTransactionRequest>()
            context(employeeJwt(call)) { api.paymentsReverse(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
    authenticate("EmployeeJwt") {
        post("/api/finance/transfer") {
            val body = call.receive<TransferCashRequest>()
            context(employeeJwt(call)) { api.transfer(call, body) }
            call.respond(HttpStatusCode.OK, Unit)
        }
    }
}
