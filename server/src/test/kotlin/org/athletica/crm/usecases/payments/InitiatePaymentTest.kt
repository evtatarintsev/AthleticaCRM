package org.athletica.crm.usecases.payments

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.payment.DbPayments
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentCreateRequest
import org.athletica.crm.domain.payment.PaymentCreateResult
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.PaymentGatewayError
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock

/** Тесты сценария [initiatePayment]: право на баланс организации и проверка суммы до обращения к шлюзу, сбой шлюза. */
class InitiatePaymentTest {
    private val payments = DbPayments(Clock.System)
    private val audit = PostgresAuditLog()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    @Test
    fun `нулевая сумма отклоняется без вызова шлюза`() = assertRejectedWithoutGateway(Money(0, Currency.RUB))

    @Test
    fun `отрицательная сумма отклоняется без вызова шлюза`() = assertRejectedWithoutGateway(Money(-10_000, Currency.RUB))

    @Test
    fun `без права на баланс организации — отказ без вызова шлюза`() =
        runTest {
            val ctx = paymentTestContext(permitted = false)
            val gateway = RecordingGateway()

            val error = assertFailsWith<AppError> { initiate(ctx, gateway, Money(100_000, Currency.RUB)) }

            assertEquals("PERMISSION_DENIED", error.code)
            assertEquals(0, gateway.calls)
            assertEquals(0, paymentCount(ctx.orgId))
        }

    @Test
    fun `положительная сумма создаёт ожидающий платёж`() =
        runTest {
            val ctx = paymentTestContext()
            val gateway = RecordingGateway()

            val result = initiate(ctx, gateway, Money(100_000, Currency.RUB))

            val response = result
            assertEquals("https://yookassa.ru/pay/ext_1", response.confirmationUrl)
            assertEquals(1, gateway.calls)
            assertEquals("pending", paymentStatus("ext_1"))
        }

    @Test
    fun `сбой шлюза поднимается как PaymentGatewayError без записи платежа`() =
        runTest {
            val ctx = paymentTestContext()
            val gateway = RecordingGateway(failure = PaymentGatewayError("шлюз недоступен"))

            val result = assertFailsWith<PaymentGatewayError> { initiate(ctx, gateway, Money(100_000, Currency.RUB)) }

            result
            assertEquals(0, paymentCount(ctx.orgId))
        }

    private fun assertRejectedWithoutGateway(amount: Money) =
        runTest {
            val ctx = paymentTestContext()
            val gateway = RecordingGateway()

            val result = assertFailsWith<AppError> { initiate(ctx, gateway, amount) }

            val error = result
            assertEquals("PAYMENT_AMOUNT_NOT_POSITIVE", error.code)
            assertEquals(0, gateway.calls)
            assertEquals(0, paymentCount(ctx.orgId))
        }

    private suspend fun initiate(
        ctx: EmployeeRequestContext,
        gateway: PaymentGateway,
        amount: Money,
    ) = context(ctx) { initiatePayment(TestPostgres.db, audit, payments, gateway, amount, "Пополнение") }

    /** Шлюз-заглушка: считает вызовы и либо возвращает платёж `ext_N`, либо поднимает [failure]. */
    private class RecordingGateway(
        private val failure: PaymentGatewayError? = null,
    ) : PaymentGateway {
        /** Число обращений к шлюзу. */
        var calls = 0
            private set

        override suspend fun createPayment(request: PaymentCreateRequest): PaymentCreateResult {
            calls++
            if (failure != null) {
                throw failure
            }
            return PaymentCreateResult("ext_$calls", "https://yookassa.ru/pay/ext_$calls")
        }

        override suspend fun payment(externalPaymentId: String): GatewayPayment? = null
    }
}
