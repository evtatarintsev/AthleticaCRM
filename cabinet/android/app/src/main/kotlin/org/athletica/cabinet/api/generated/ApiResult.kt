// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.athletica.cabinet.api.generated

import io.ktor.client.call.NoTransformationFoundException
import io.ktor.client.call.body
import io.ktor.client.request.forms.ChannelProvider
import io.ktor.client.request.forms.FormBuilder
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.isSuccess
import io.ktor.serialization.ContentConvertException
import io.ktor.utils.io.ByteReadChannel
import java.io.IOException
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/** Результат вызова API: значение или ошибка. Ошибки — значения, а не исключения. */
sealed interface ApiResult<out T> {
    /** Успешный ответ со значением [value]. */
    data class Success<out T>(
        val value: T,
    ) : ApiResult<T>

    /** Неуспешный вызов с ошибкой [error]. */
    data class Failure(
        val error: ApiError,
    ) : ApiResult<Nothing>
}

/** Ошибка вызова API; места обработки разбирают варианты исчерпывающим `when`. */
sealed interface ApiError {
    /** Сервер отклонил запрос (4xx) с кодом [status]: [code] и [message] из `ErrorResponse`, пустые без него. */
    data class Business(
        val status: Int,
        val code: String,
        val message: String,
    ) : ApiError

    /** Нет действующего сеанса: 401, и обновить сеанс не удалось. */
    data object Unauthenticated : ApiError

    /** Сеть недоступна или сервер ответил 5xx. */
    data object Unavailable : ApiError

    /** Ответ эндпоинта [endpoint] не совпал с контрактом: [details]. */
    data class Contract(
        val endpoint: String,
        val details: String,
    ) : ApiError
}

/** Файл multipart-части с именем [fileName] и типом [contentType]; [open] открывает поток, файл не читается в память целиком. */
class UploadFile(
    val fileName: String,
    val contentType: ContentType,
    val size: Long?,
    val open: () -> ByteReadChannel,
)

/** Добавляет в форму часть-файл [file] под именем [key]. */
internal fun FormBuilder.appendFile(
    key: String,
    file: UploadFile,
) {
    val headers =
        Headers.build {
            append(HttpHeaders.ContentType, file.contentType.toString())
            append(HttpHeaders.ContentDisposition, "filename=\"${file.fileName.replace("\"", "")}\"")
        }
    append(key, ChannelProvider(file.size, file.open), headers)
}

/** Ответ [send] эндпоинта [endpoint] с JSON-телом типа [T]. */
internal suspend inline fun <reified T> apiJson(
    endpoint: String,
    send: () -> HttpResponse,
): ApiResult<T> {
    val response =
        try {
            send()
        } catch (e: IOException) {
            return ApiResult.Failure(ApiError.Unavailable)
        }
    if (!response.status.isSuccess()) {
        return ApiResult.Failure(failure(response))
    }
    return try {
        ApiResult.Success(response.body<T>())
    } catch (e: ContentConvertException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: SerializationException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: NoTransformationFoundException) {
        ApiResult.Failure(ApiError.Contract(endpoint, e.message.orEmpty()))
    } catch (e: IOException) {
        ApiResult.Failure(ApiError.Unavailable)
    }
}

/** Ответ [send] эндпоинта без тела ответа. */
@Suppress("UNUSED_PARAMETER")
internal suspend inline fun apiUnit(
    endpoint: String,
    send: () -> HttpResponse,
): ApiResult<Unit> {
    val response =
        try {
            send()
        } catch (e: IOException) {
            return ApiResult.Failure(ApiError.Unavailable)
        }
    return if (response.status.isSuccess()) ApiResult.Success(Unit) else ApiResult.Failure(failure(response))
}

/** Ошибка по неуспешному ответу [response]. */
internal suspend fun failure(response: HttpResponse): ApiError {
    if (response.status == HttpStatusCode.Unauthorized) {
        return ApiError.Unauthenticated
    }
    if (response.status.value !in 400..499) {
        return ApiError.Unavailable
    }
    val body =
        try {
            Json.parseToJsonElement(response.bodyAsText()) as? JsonObject
        } catch (e: SerializationException) {
            null
        } catch (e: IOException) {
            null
        }
    val text = { key: String -> (body?.get(key) as? JsonPrimitive)?.contentOrNull.orEmpty() }
    return ApiError.Business(response.status.value, text("code"), text("message"))
}
