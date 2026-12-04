package org.athletica.infra.smsru

import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.core.read.ListAppender
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import org.athletica.crm.domain.clientapp.codes.CALL_REGION_NOT_SUPPORTED
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.slf4j.LoggerFactory
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue

/** Тесты клиента `callcheck` sms.ru [SmsRuApi] и проверки региона [SmsRuCallCheck] на [MockEngine]. */
class SmsRuApiTest {
    private val phone = PhoneDigits.from("+7 999 123-45-67") ?: error("номер")
    private val requests = mutableListOf<HttpRequestData>()

    /** Клиент с ключом `secret-api-id` поверх заглушки [handler]. */
    private fun api(handler: suspend MockRequestHandleScope.(HttpRequestData) -> HttpResponseData): SmsRuApi =
        SmsRuApi(
            HttpClient(
                MockEngine { request ->
                    requests += request
                    handler(request)
                },
            ) {
                install(HttpTimeout)
                expectSuccess = false
            },
            apiId = "secret-api-id",
            baseUrl = "https://sms.test",
        )

    private fun MockRequestHandleScope.json(body: String, status: HttpStatusCode = HttpStatusCode.OK): HttpResponseData = respond(body, status, headersOf(HttpHeaders.ContentType, "application/json"))

    /** Ответ `callcheck/status` с [checkStatus]. */
    private fun statusApi(checkStatus: String) = api { json("""{"status":"OK","status_code":100,"check_status":$checkStatus,"check_status_text":"т"}""") }

    @Test
    fun `номер для звонка с плюсом и оформлением — только цифры`() =
        runTest {
            listOf("+78007779999", "+7 (800) 777-99-99").forEach { callPhone ->
                val api = api { json("""{"status":"OK","status_code":100,"check_id":"201737-542","call_phone":"$callPhone"}""") }

                val started = assertIs<CallCheckStart.Started>(api.add(phone, null))
                assertEquals("78007779999", started.callPhone)
            }
        }

    @Test
    fun `код 100 на запуск — проверка запущена, ключ, номер и IP в запросе`() =
        runTest {
            val api =
                api {
                    json(
                        """{"status":"OK","status_code":100,"check_id":"201737-542","call_phone":"78005008275","call_phone_pretty":"+7 (800) 500-8275",""" +
                            """"call_phone_html":"<a href=\"callto:78005008275\">+7 (800) 500-8275</a>"}""",
                    )
                }

            val result = api.add(phone, "203.0.113.7")

            val started = assertIs<CallCheckStart.Started>(result)
            assertEquals("201737-542", started.checkId)
            assertEquals("78005008275", started.callPhone)
            val url = requests.single().url
            assertEquals("/callcheck/add", url.encodedPath)
            assertEquals("secret-api-id", url.parameters["api_id"])
            assertEquals("79991234567", url.parameters["phone"])
            assertEquals("203.0.113.7", url.parameters["ip"])
            assertEquals("1", url.parameters["json"])
        }

    @Test
    fun `код 202 — ошибка с причиной от sms ru`() =
        runTest {
            val result = api { json("""{"status":"ERROR","status_code":202,"status_text":"Неправильно указан номер"}""") }.add(phone, null)

            assertEquals(CallCheckStart.Failed("202 Неправильно указан номер"), result)
        }

    @Test
    fun `статусы 400 401 402 — ждём звонка, подтверждено, истекло`() =
        runTest {
            assertEquals(CallCheckStatus.Pending, statusApi("400").status("c-1"))
            assertEquals(CallCheckStatus.Confirmed, statusApi("401").status("c-1"))
            assertEquals(CallCheckStatus.Expired, statusApi("402").status("c-1"))
            assertEquals("c-1", requests.last().url.parameters["check_id"])
        }

    @Test
    fun `ошибка на запросе статуса — не подтверждение`() =
        runTest {
            val result = api { json("""{"status":"ERROR","status_code":202,"status_text":"Неверный check_id"}""") }.status("c-1")

            assertIs<CallCheckStatus.Failed>(result)
        }

    @Test
    fun `поле-объект вместо значения — ошибка, а не исключение`() =
        runTest {
            assertIs<CallCheckStatus.Failed>(statusApi("""{"code":401}""").status("c-1"))
            val started = api { json("""{"status":"OK","status_code":100,"check_id":["c-1"],"call_phone":"78005008275"}""") }.add(phone, null)
            assertEquals(CallCheckStart.Failed("NO_CHECK_ID"), started)
        }

    @Test
    fun `не JSON — ошибка с HTTP-статусом`() =
        runTest {
            assertEquals(CallCheckStart.Failed("HTTP 502"), api { respond("Bad gateway", HttpStatusCode.BadGateway) }.add(phone, null))
        }

    @Test
    fun `таймаут и сеть — ошибка`() =
        runTest {
            assertEquals(CallCheckStart.Failed("TIMEOUT"), api { request -> throw HttpRequestTimeoutException(request.url.toString(), 5_000) }.add(phone, null))
            assertIs<CallCheckStatus.Failed>(api { throw IOException("down") }.status("c-1"))
        }

    @Test
    fun `журнал ошибки — причина и 4 цифры номера, без ключа`() =
        runTest {
            val logger = LoggerFactory.getLogger(SmsRuApi::class.java) as Logger
            val logs = ListAppender<ILoggingEvent>().apply { start() }
            logger.addAppender(logs)
            try {
                api { json("""{"status":"ERROR","status_code":201,"status_text":"Недостаточно средств"}""") }.add(phone, null)
            } finally {
                logger.detachAppender(logs)
            }

            val message = logs.list.single().formattedMessage
            assertTrue(message.contains("Недостаточно средств"), message)
            assertTrue(message.contains("*4567"), message)
            assertFalse(message.contains("79991234567"), message)
            assertFalse(message.contains("secret-api-id"), message)
        }

    @Test
    fun `номера не из России — ошибка региона без запроса в sms ru`() =
        runTest {
            val check = SmsRuCallCheck(api { error("sms.ru не вызывается") })

            listOf("+7 701 123-45-67", "+7 600 123-45-67", "+375 29 123-45-67").forEach {
                assertEquals(CallCheckStart.Failed(CALL_REGION_NOT_SUPPORTED), check.start(PhoneDigits.from(it) ?: error("номер"), null))
            }
            assertEquals(emptyList(), requests)
        }
}
