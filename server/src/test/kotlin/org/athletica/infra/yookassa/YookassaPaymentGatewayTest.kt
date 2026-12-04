package org.athletica.infra.yookassa

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import io.ktor.serialization.kotlinx.json.json
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentGatewayError
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull

/** Запрос платежа у ЮKassa ([YookassaPaymentGateway.payment]) на [MockEngine]. */
class YookassaPaymentGatewayTest {
    private val requests = mutableListOf<HttpRequestData>()

    /** Шлюз поверх заглушки, отвечающей телом [body] со статусом [status]. */
    private fun gateway(status: HttpStatusCode, body: String) =
        YookassaPaymentGateway(
            YookassaApi(
                HttpClient(
                    MockEngine { request ->
                        requests += request
                        respond(body, status, headersOf(HttpHeaders.ContentType, "application/json"))
                    },
                ) { install(ContentNegotiation) { json(Json { ignoreUnknownKeys = true }) } },
                YookassaConfig("shop", "secret", testMode = true, returnUrl = "https://example.com", endpointUrl = "https://yookassa.test/v3"),
            ),
        )

    @Test
    fun `оплаченный платёж — статус, сумма и валюта из ответа`() =
        runTest {
            val payment =
                gateway(HttpStatusCode.OK, """{"id":"p/1","status":"succeeded","paid":true,"amount":{"value":"1200.50","currency":"RUB"}}""")
                    .payment("p/1")

            assertEquals(GatewayPayment(succeeded = true, amount = Money(120_050, Currency.RUB)), payment)
            val request = requests.single()
            assertEquals(HttpMethod.Get, request.method)
            assertEquals("https://yookassa.test/v3/payments/p%2F1", request.url.toString())
            assertEquals(YookassaConfig("shop", "secret", true, "").basicAuthHeader, request.headers[HttpHeaders.Authorization])
        }

    @Test
    fun `ожидающий платёж не подтверждён`() =
        runTest {
            val payment = gateway(HttpStatusCode.OK, """{"id":"p1","status":"pending","amount":{"value":"10.00","currency":"RUB"}}""").payment("p1")

            assertEquals(false, payment?.succeeded)
        }

    @Test
    fun `неизвестный платёж — null`() =
        runTest {
            assertNull(gateway(HttpStatusCode.NotFound, """{"type":"error","code":"not_found"}""").payment("nope"))
        }

    @Test
    fun `прочая ошибка API — сбой шлюза`() =
        runTest {
            assertFailsWith<PaymentGatewayError> { gateway(HttpStatusCode.InternalServerError, """{"type":"error","code":"internal_server_error"}""").payment("p1") }
        }
}
