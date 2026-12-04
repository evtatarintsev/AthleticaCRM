package org.athletica.crm.usecases.payments

import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.core.errors.ensureNotNull
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentAlreadyProcessed
import org.athletica.crm.domain.payment.PaymentNotConfirmed
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.storage.Database

/**
 * Подтверждает оплату платежа [externalPaymentId] шлюза [gatewayName] и зачисляет его сумму
 * на баланс организации, если шлюз сам подтверждает оплату: [gatewayPayment] — платёж по данным шлюза,
 * в статусе успешной оплаты и с той же суммой и валютой, что у ожидающего платежа. Иначе поднимается
 * [PaymentNotConfirmed], и данные не меняются.
 *
 * Отметка оплаты и зачисление выполняются в одной транзакции: любой отказ, поднятый внутри,
 * откатывает обе записи, и платёж остаётся ожидающим.
 * Неизвестный или уже оплаченный платёж поднимается как [PaymentAlreadyProcessed] без изменения данных —
 * вызывающий трактует это как допустимое повторное уведомление.
 */
suspend fun confirmPayment(
    db: Database,
    payments: Payments,
    orgBalances: OrgBalances,
    gatewayName: String,
    externalPaymentId: String,
    gatewayPayment: GatewayPayment?,
) {
    ensureNotNull(gatewayPayment) { PaymentNotConfirmed(externalPaymentId, "платёж неизвестен шлюзу") }
    ensure(gatewayPayment.succeeded) { PaymentNotConfirmed(externalPaymentId, "платёж не оплачен") }
    db.transaction {
        val payment = payments.markAsPaid(gatewayName, externalPaymentId)
        ensure(payment.amount == gatewayPayment.amount) {
            PaymentNotConfirmed(externalPaymentId, "у шлюза сумма ${gatewayPayment.amount}, ожидалась ${payment.amount}")
        }
        context(SystemContexts.forOrg(payment.orgId)) {
            orgBalances.current().replenish(
                amount = payment.amount,
                description = "Пополнение баланса, платёж #${payment.externalPaymentId}",
            )
        }
    }
}
