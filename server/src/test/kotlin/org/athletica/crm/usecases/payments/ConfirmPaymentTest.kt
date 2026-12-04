package org.athletica.crm.usecases.payments

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.athletica.crm.domain.payment.DbPayments
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentAlreadyProcessed
import org.athletica.crm.domain.payment.PaymentNotConfirmed
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock

/** Тесты сценария [confirmPayment]: сверка со шлюзом, атомарность подтверждения и зачисления, повторное уведомление. */
class ConfirmPaymentTest {
    private val payments = DbPayments(Clock.System)
    private val orgBalances = DbOrgBalances()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    @Test
    fun `успешная оплата отмечает платёж и зачисляет сумму`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_ok", Money(100_000, Currency.RUB))

            confirm("ext_ok", Money(100_000, Currency.RUB))

            assertEquals("paid", paymentStatus("ext_ok"))
            assertEquals(1, orgBalanceEntryCount(ctx.orgId))
            val balance = TestPostgres.db.transaction { context(ctx) { orgBalances.current() } }
            assertEquals(Money(100_000, Currency.RUB), balance.totalAmount)
        }

    @Test
    fun `отказ зачисления откатывает отметку оплаты`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_usd", Money(100_000, Currency.USD))

            val result = assertFailsWith<AppError> { confirm("ext_usd", Money(100_000, Currency.USD)) }

            val error = result
            assertEquals("BALANCE_CURRENCY_MISMATCH", error.code)
            assertEquals("pending", paymentStatus("ext_usd"))
            assertEquals(0, orgBalanceEntryCount(ctx.orgId))
        }

    @Test
    fun `повторное уведомление не зачисляет второй раз`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_twice", Money(50_000, Currency.RUB))

            confirm("ext_twice", Money(50_000, Currency.RUB))
            val second = assertFailsWith<PaymentAlreadyProcessed> { confirm("ext_twice", Money(50_000, Currency.RUB)) }

            second
            assertEquals("paid", paymentStatus("ext_twice"))
            assertEquals(1, orgBalanceEntryCount(ctx.orgId))
        }

    @Test
    fun `неизвестный платёж ничего не меняет`() =
        runTest {
            val ctx = paymentTestContext()

            val result = assertFailsWith<PaymentAlreadyProcessed> { confirm("ext_unknown", Money(100, Currency.RUB)) }

            result
            assertEquals(0, orgBalanceEntryCount(ctx.orgId))
        }

    @Test
    fun `поддельное уведомление о неоплаченном платеже ничего не меняет`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_pending", Money(100_000, Currency.RUB))

            assertFailsWith<PaymentNotConfirmed> { confirm("ext_pending", Money(100_000, Currency.RUB), succeeded = false) }

            assertEquals("pending", paymentStatus("ext_pending"))
            assertEquals(0, orgBalanceEntryCount(ctx.orgId))
        }

    @Test
    fun `платёж, неизвестный шлюзу, ничего не меняет`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_forged", Money(100_000, Currency.RUB))

            assertFailsWith<PaymentNotConfirmed> { confirmPayment(TestPostgres.db, payments, orgBalances, "yookassa", "ext_forged", gatewayPayment = null) }

            assertEquals("pending", paymentStatus("ext_forged"))
            assertEquals(0, orgBalanceEntryCount(ctx.orgId))
        }

    @Test
    fun `другая сумма у шлюза оставляет платёж ожидающим`() =
        runTest {
            val ctx = paymentTestContext()
            insertPendingPayment(ctx, "ext_amount", Money(100_000, Currency.RUB))

            assertFailsWith<PaymentNotConfirmed> { confirm("ext_amount", Money(100, Currency.RUB)) }

            assertEquals("pending", paymentStatus("ext_amount"))
            assertEquals(0, orgBalanceEntryCount(ctx.orgId))
        }

    /** Подтверждает платёж [externalPaymentId], который шлюз знает с суммой [amount] и признаком оплаты [succeeded]. */
    private suspend fun confirm(externalPaymentId: String, amount: Money, succeeded: Boolean = true) = confirmPayment(TestPostgres.db, payments, orgBalances, "yookassa", externalPaymentId, GatewayPayment(succeeded, amount))

    private suspend fun insertPendingPayment(
        ctx: EmployeeRequestContext,
        externalPaymentId: String,
        amount: Money,
    ) {
        TestPostgres.db.transaction {
            context(ctx) {
                payments.create(
                    gatewayName = "yookassa",
                    externalPaymentId = externalPaymentId,
                    amount = amount,
                    description = "Пополнение",
                    confirmationUrl = "https://yookassa.ru/pay/$externalPaymentId",
                )
            }
        }
    }
}
