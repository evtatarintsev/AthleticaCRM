package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.PaymentsApi
import org.athletica.crm.api.generated.models.InitiatePaymentRequest
import org.athletica.crm.api.generated.models.PaymentUrlResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.payments.initiatePayment

/** Реализация [PaymentsApi]: создание платежа и URL формы оплаты ЮKassa. */
context(db: Database, audit: AuditLog)
fun paymentsApi(
    payments: Payments,
    paymentGateway: PaymentGateway,
): PaymentsApi =
    object : PaymentsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun initiate(call: RoutingCall, body: InitiatePaymentRequest): PaymentUrlResponse = initiatePayment(db, audit, payments, paymentGateway, Money(body.amount, ctx.currency), body.description)
    }
