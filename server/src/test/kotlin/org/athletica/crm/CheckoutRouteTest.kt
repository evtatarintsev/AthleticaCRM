package org.athletica.crm

import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.payment.Payment
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.storage.Transaction
import org.junit.Before
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Тесты адреса webhook-уведомлений ЮKassa: маршрут живёт под `/api` и не требует сессии сотрудника.
 */
class CheckoutRouteTest {
    private lateinit var di: Di

    @Before
    fun setUp() {
        TestPostgres.truncate()
        di = testDi()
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
    fun `уведомление без авторизации доходит до проверки подписи`() =
        withServer {
            val response = client.post("/api/checkout/yookassa") { setBody("{}") }
            assertEquals(HttpStatusCode.Forbidden, response.status)
        }

    @Test
    fun `повторное уведомление о неизвестном или оплаченном платеже — 200`() =
        withServer {
            val response = webhook()
            assertEquals(HttpStatusCode.OK, response.status)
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
            )
        withServer {
            assertEquals(HttpStatusCode.InternalServerError, webhook().status)
        }
    }

    /** Подписанное тестовым ключом уведомление об успешной оплате неизвестного платежа. */
    private suspend fun ApplicationTestBuilder.webhook() =
        client.post("/api/checkout/yookassa") {
            val payload =
                """{"type":"notification","event":"payment.succeeded","object":{"id":"unknown-payment","status":"succeeded","amount":{"value":"100.00","currency":"RUB"}}}"""
            val mac = Mac.getInstance("HmacSHA256").apply { init(SecretKeySpec("test".toByteArray(), "HmacSHA256")) }
            header("X-HMAC-SHA256", mac.doFinal(payload.toByteArray()).joinToString("") { "%02x".format(it) })
            setBody(payload)
        }

    @Test
    fun `старый адрес вне api не обслуживается`() =
        withServer {
            val response = client.post("/checkout/yookassa") { setBody("{}") }
            assertEquals(HttpStatusCode.NotFound, response.status)
        }
}
