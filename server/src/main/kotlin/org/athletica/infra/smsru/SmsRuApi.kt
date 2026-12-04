package org.athletica.infra.smsru

import io.ktor.client.HttpClient
import io.ktor.client.engine.okhttp.OkHttp
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.timeout
import io.ktor.client.request.get
import io.ktor.client.request.parameter
import io.ktor.client.statement.bodyAsText
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.slf4j.LoggerFactory
import java.io.IOException
import java.net.SocketTimeoutException
import kotlin.coroutines.cancellation.CancellationException
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

/**
 * Клиент `callcheck` sms.ru поверх [client] с ключом API платформы [apiId]. Ошибка, отказ или
 * отсутствие ответа за [requestTimeout] — исход «ошибка» с причиной. В журнал пишутся метод, причина
 * и последние 4 цифры номера; ключ API и полный номер — никогда.
 */
class SmsRuApi(
    private val client: HttpClient,
    private val apiId: String,
    private val baseUrl: String = "https://sms.ru",
    private val requestTimeout: Duration = 5.seconds,
) {
    private val logger = LoggerFactory.getLogger(SmsRuApi::class.java)

    /** `callcheck/add`: запускает проверку номера [phone]; [ip] — IP человека. Номер для звонка — только цифры. */
    suspend fun add(phone: PhoneDigits, ip: String?): CallCheckStart {
        val response =
            when (val result = call("callcheck/add", mapOf("phone" to phone.value, "ip" to ip))) {
                is Reply.Ok -> result.body
                is Reply.Failed -> return failedStart(phone, result.reason)
            }
        val checkId = response.field("check_id")
        val callPhone = response.field("call_phone")?.let { PhoneDigits.from(it) }?.value
        if (checkId == null || callPhone == null) {
            return failedStart(phone, "NO_CHECK_ID")
        }
        return CallCheckStart.Started(checkId, callPhone, response.field("call_phone_html"))
    }

    /** `callcheck/status`: статус проверки [checkId]. */
    suspend fun status(checkId: String): CallCheckStatus {
        val response =
            when (val result = call("callcheck/status", mapOf("check_id" to checkId))) {
                is Reply.Ok -> result.body
                is Reply.Failed -> return failedStatus(result.reason)
            }
        return when (val status = response.field("check_status")) {
            "400" -> CallCheckStatus.Pending
            "401" -> CallCheckStatus.Confirmed
            "402" -> CallCheckStatus.Expired
            else -> failedStatus("CHECK_STATUS $status")
        }
    }

    /** Исход «проверка не запущена» с причиной [reason]; пишет её в журнал с концом номера [phone]. */
    private fun failedStart(phone: PhoneDigits, reason: String): CallCheckStart.Failed {
        logger.error("sms.ru callcheck/add: проверка *{} не запущена ({})", phone.value.takeLast(4), reason)
        return CallCheckStart.Failed(reason)
    }

    /** Исход «статус не получен» с причиной [reason]. */
    private fun failedStatus(reason: String): CallCheckStatus.Failed {
        logger.warn("sms.ru callcheck/status: статус не получен ({})", reason)
        return CallCheckStatus.Failed(reason)
    }

    /** Вызывает метод [method] с параметрами [params] (`null` не передаются); успех — `status = OK` и `status_code = 100`. */
    private suspend fun call(method: String, params: Map<String, String?>): Reply {
        val (status, text) =
            try {
                client.get("$baseUrl/$method") {
                    parameter("api_id", apiId)
                    parameter("json", 1)
                    params.forEach { (name, value) -> value?.let { parameter(name, it) } }
                    timeout {
                        requestTimeoutMillis = requestTimeout.inWholeMilliseconds
                        socketTimeoutMillis = requestTimeout.inWholeMilliseconds
                    }
                }.let { it.status.value to it.bodyAsText() }
            } catch (e: CancellationException) {
                throw e
            } catch (e: HttpRequestTimeoutException) {
                return Reply.Failed(TIMEOUT)
            } catch (e: SocketTimeoutException) {
                return Reply.Failed(TIMEOUT)
            } catch (e: IOException) {
                return Reply.Failed("UNAVAILABLE ${e.javaClass.simpleName}")
            }
        val body =
            try {
                json.parseToJsonElement(text) as? JsonObject
            } catch (e: SerializationException) {
                null
            } ?: return Reply.Failed("HTTP $status")
        if (body.field("status") != "OK" || body.field("status_code") != "100") {
            return Reply.Failed(listOfNotNull(body.field("status_code") ?: "HTTP $status", body.field("status_text")).joinToString(" "))
        }
        return Reply.Ok(body)
    }

    /** Ответ sms.ru: тело успешного ответа или причина ошибки. */
    private sealed interface Reply {
        /** Успешный ответ [body]. */
        data class Ok(val body: JsonObject) : Reply

        /** Ошибка с причиной [reason]. */
        data class Failed(val reason: String) : Reply
    }

    private companion object {
        /** Причина ошибки, когда sms.ru не ответил вовремя. */
        const val TIMEOUT = "TIMEOUT"

        /** JSON sms.ru: лишние поля игнорируются. */
        val json = Json { ignoreUnknownKeys = true }

        /** Строковое значение поля [name] (число — тоже строкой); `null`, если поля нет. */
        fun JsonObject.field(name: String): String? = (get(name) as? JsonPrimitive)?.takeIf { it !is JsonNull }?.contentOrNull
    }
}

/** HTTP-клиент для sms.ru: ответы с ошибкой не бросают исключений, их разбирает [SmsRuApi]. */
fun createSmsRuHttpClient(): HttpClient =
    HttpClient(OkHttp) {
        install(HttpTimeout) {
            connectTimeoutMillis = 5_000
        }
        expectSuccess = false
    }
