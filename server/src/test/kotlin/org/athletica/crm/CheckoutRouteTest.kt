package org.athletica.crm

import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.Payment
import org.athletica.crm.domain.payment.PaymentCreateRequest
import org.athletica.crm.domain.payment.PaymentCreateResult
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.PaymentGatewayError
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.storage.Transaction
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Тесты адреса webhook-уведомлений ЮKassa: маршрут живёт под `/api`, не требует сессии сотрудника
 * и не доверяет телу уведомления — платёж запрашивается у шлюза.
 */
class CheckoutRouteTest {
    private lateinit var di: Di

    /** Идентификаторы платежей, которые маршрут запросил у шлюза. */
    private val asked = mutableListOf<String>()

    @Before
    fun setUp() {
        TestPostgres.truncate()
        di = testDi()
    }

    /** Шлюз, отвечающий на запрос платежа [answer]. */
    private fun gateway(answer: suspend (String) -> GatewayPayment?) =
        object : PaymentGateway {
            override suspend fun createPayment(request: PaymentCreateRequest): PaymentCreateResult = throw UnsupportedOperationException()

            override suspend fun payment(externalPaymentId: String): GatewayPayment? {
                asked += externalPaymentId
                return answer(externalPaymentId)
            }
        }

    /** Запускает тестовый сервер с конфигурацией приложения и выполняет [block]. */
    private fun withServer(block: suspend ApplicationTestBuilder.() -> Unit) =
        testApplication {
            application {
                context(di) {
                    configureServer()
                }
            }
            block()
        }

    @Test
    fun `уведомление без авторизации проверяется у шлюза, неизвестный платёж — 200`() {
        di = testDi(paymentGateway = gateway { null })
        withServer {
            assertEquals(HttpStatusCode.OK, webhook().status)
            assertEquals(listOf("unknown-payment"), asked)
        }
    }

    @Test
    fun `неразборчивое тело — 400 без обращения к шлюзу`() {
        di = testDi(paymentGateway = gateway { null })
        withServer {
            val response = client.post("/api/checkout/yookassa") { setBody("{}") }
            assertEquals(HttpStatusCode.BadRequest, response.status)
            assertEquals(emptyList(), asked)
        }
    }

    @Test
    fun `неоплаченный у шлюза платёж — 200 без изменений`() {
        di = testDi(paymentGateway = gateway { GatewayPayment(succeeded = false, amount = Money(10_000, Currency.RUB)) })
        withServer {
            assertEquals(HttpStatusCode.OK, webhook().status)
        }
    }

    @Test
    fun `шлюз недоступен — 500, чтобы ЮKassa повторила доставку`() {
        di = testDi(paymentGateway = gateway { throw PaymentGatewayError("ЮKassa недоступна") })
        withServer {
            assertEquals(HttpStatusCode.InternalServerError, webhook().status)
        }
    }

    @Test
    fun `сбой зачисления — 500, чтобы ЮKassa повторила доставку`() {
        di =
            testDi(
                object : Payments {
                    context(ctx: EmployeeRequestContext, tr: Transaction)
                    override suspend fun create(
                        gatewayName: String,
                        externalPaymentId: String,
                        amount: Money,
                        description: String,
                        confirmationUrl: String,
                    ): Payment = throw UnsupportedOperationException()

                    context(tr: Transaction)
                    override suspend fun markAsPaid(gatewayName: String, externalPaymentId: String): Payment = throw CommonDomainError("CREDIT_FAILED", "Зачисление не удалось")
                },
                paymentGateway = gateway { GatewayPayment(succeeded = true, amount = Money(10_000, Currency.RUB)) },
            )
        withServer {
            assertEquals(HttpStatusCode.InternalServerError, webhook().status)
        }
    }

    /** Неподписанное уведомление об успешной оплате платежа `unknown-payment`. */
    private suspend fun ApplicationTestBuilder.webhook() =
        client.post("/api/checkout/yookassa") {
            setBody("""{"type":"notification","event":"payment.succeeded","object":{"id":"unknown-payment","status":"succeeded","amount":{"value":"100.00","currency":"RUB"}}}""")
        }

    @Test
    fun `старый адрес вне api не обслуживается`() =
        withServer {
            val response = client.post("/checkout/yookassa") { setBody("{}") }
            assertEquals(HttpStatusCode.NotFound, response.status)
        }
}
