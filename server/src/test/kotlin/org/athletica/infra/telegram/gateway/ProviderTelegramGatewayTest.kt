package org.athletica.infra.telegram.gateway

import arrow.core.getOrElse
import arrow.core.raise.context.either
import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.content.TextContent
import kotlinx.coroutines.test.runTest
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.telegramgateway.GatewayCode
import org.athletica.crm.domain.telegramgateway.GatewayCodeResult
import org.athletica.crm.domain.telegramgateway.GatewayCodeTtl
import org.athletica.infra.messaging.telegram.mockTelegramClient
import org.athletica.infra.messaging.telegram.respondJson
import org.slf4j.LoggerFactory
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Тесты отправки кода [ProviderTelegramGateway] с токеном платформы на заглушке Gateway API. */
class ProviderTelegramGatewayTest {
    private val phone = PhoneDigits.from("+7 900 123-45-67") ?: error("номер")
    private val code = either { GatewayCode.from("482915") }.getOrElse { error(it.message) }
    private val ttl = either { GatewayCodeTtl.from(300) }.getOrElse { error(it.message) }
    private val requests = mutableListOf<HttpRequestData>()

    /** Сервис с токеном [token] поверх заглушки, отвечающей [responses] по имени метода Gateway. */
    private fun gateway(token: String = "platform-token", responses: (String) -> String?): ProviderTelegramGateway =
        ProviderTelegramGateway(
            TelegramGatewayApi(
                listOf(
                    mockTelegramClient { request ->
                        requests += request
                        val body = responses(request.url.encodedPath.substringAfterLast('/')) ?: throw IOException("down")
                        respondJson(body)
                    },
                ),
            ),
            token,
        )

    private val HttpRequestData.gatewayMethod: String get() = url.encodedPath.substringAfterLast('/')

    private val HttpRequestData.text: String get() = (body as TextContent).text

    @Test
    fun `токен не задан — ошибка «не настроено» без обращения к Telegram`() =
        runTest {
            val result = gateway(token = " ") { error("Gateway не вызывается") }.send(phone, code, ttl)

            assertEquals<GatewayCodeResult>(GatewayCodeResult.Failed("NOT_CONFIGURED"), result)
            assertEquals(emptyList(), requests)
        }

    @Test
    fun `код отправлен с токеном платформы`() =
        runTest {
            val gateway =
                gateway { method ->
                    when (method) {
                        "checkSendAbility" -> """{"ok":true,"result":{"request_id":"r-1","request_cost":0.01,"remaining_balance":4.27}}"""
                        else -> """{"ok":true,"result":{"request_id":"r-1","request_cost":0}}"""
                    }
                }

            assertEquals<GatewayCodeResult>(GatewayCodeResult.Sent("r-1"), gateway.send(phone, code, ttl))

            assertEquals(listOf("checkSendAbility", "sendVerificationMessage"), requests.map { it.gatewayMethod })
            assertEquals(listOf("Bearer platform-token"), requests.map { it.headers[HttpHeaders.Authorization] }.distinct())
            assertTrue(requests.last().text.contains(""""request_id":"r-1""""), requests.last().text)
        }

    @Test
    fun `отрицательная проверка — Undeliverable без отправки`() =
        runTest {
            val result = gateway { """{"ok":false,"error":"PHONE_NUMBER_NOT_FOUND"}""" }.send(phone, code, ttl)

            assertEquals<GatewayCodeResult>(GatewayCodeResult.Undeliverable, result)
            assertEquals(listOf("checkSendAbility"), requests.map { it.gatewayMethod })
        }

    @Test
    fun `ошибки Gateway — Failed с причиной`() =
        runTest {
            assertEquals<GatewayCodeResult>(GatewayCodeResult.Failed("ACCESS_TOKEN_INVALID"), gateway { """{"ok":false,"error":"ACCESS_TOKEN_INVALID"}""" }.send(phone, code, ttl))
            assertEquals<GatewayCodeResult>(GatewayCodeResult.Failed("UNAVAILABLE"), gateway { null }.send(phone, code, ttl))
            val sendFails =
                gateway { method ->
                    if (method == "checkSendAbility") {
                        """{"ok":true,"result":{"request_id":"r-2","remaining_balance":4.26}}"""
                    } else {
                        """{"ok":false,"error":"BALANCE_NOT_ENOUGH"}"""
                    }
                }
            assertEquals<GatewayCodeResult>(GatewayCodeResult.Failed("BALANCE_NOT_ENOUGH"), sendFails.send(phone, code, ttl))
        }

    @Test
    fun `журнал ошибки — причина и 4 цифры номера, без кода и токена`() =
        runTest {
            val logger = LoggerFactory.getLogger(ProviderTelegramGateway::class.java) as Logger
            val logs = ListAppender<ILoggingEvent>().apply { start() }
            logger.addAppender(logs)
            try {
                gateway(token = "secret-gw-token") { method ->
                    if (method == "checkSendAbility") """{"ok":true,"result":{"request_id":"r-3"}}""" else """{"ok":false,"error":"CODE_INVALID"}"""
                }.send(phone, code, ttl)
            } finally {
                logger.detachAppender(logs)
            }

            val message = logs.list.single().formattedMessage
            assertTrue(message.contains("CODE_INVALID"), message)
            assertTrue(message.contains("*4567"), message)
            assertFalse(message.contains("79001234567"), message)
            assertFalse(message.contains("482915"), message)
            assertFalse(message.contains("secret-gw-token"), message)
        }
}
