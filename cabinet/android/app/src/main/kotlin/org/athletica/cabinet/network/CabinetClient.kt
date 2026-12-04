package org.athletica.cabinet.network

import io.ktor.client.HttpClient
import io.ktor.client.engine.HttpClientEngine
import io.ktor.client.plugins.UserAgent
import io.ktor.client.plugins.auth.Auth
import io.ktor.client.plugins.auth.clearAuthTokens
import io.ktor.client.plugins.auth.providers.BearerTokens
import io.ktor.client.plugins.auth.providers.bearer
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.request.header
import io.ktor.http.HttpHeaders
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.json.Json
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppRefreshRequest
import org.athletica.cabinet.api.generated.KtorCabinetApi
import org.athletica.cabinet.session.SessionStore
import org.athletica.cabinet.session.Tokens

/**
 * HTTP-клиент кабинета поверх движка [engine]: базовый адрес [baseUrl], `User-Agent` [userAgent]
 * (по нему сервер подписывает сеанс системой «Android»), язык устройства [language] в каждом запросе
 * и токены сеанса из [sessions]. На 401 сеанс продлевается одним `mobileRefresh`; отказ сервера
 * удаляет сеанс с устройства — приложение показывает вход. Сбой сети при продлении сеанс не трогает.
 * Токен шлётся с первым же запросом: сервер отвечает на отозванный сеанс 401 без `WWW-Authenticate`.
 */
class CabinetClient(
    engine: HttpClientEngine,
    baseUrl: String,
    userAgent: String,
    language: () -> String,
    private val sessions: SessionStore,
) {
    /** HTTP-клиент с плагинами; `expectSuccess` выключен — ошибки разбирает [api]. */
    val http: HttpClient =
        HttpClient(engine) {
            install(ContentNegotiation) {
                json(Json { ignoreUnknownKeys = true })
            }
            install(UserAgent) { agent = userAgent }
            defaultRequest {
                url(baseUrl)
                header(HttpHeaders.AcceptLanguage, language())
            }
            install(Auth) {
                bearer {
                    sendWithoutRequest { true }
                    loadTokens { sessions.current()?.let { BearerTokens(it.accessToken, it.refreshToken) } }
                    refreshTokens { refreshed(oldTokens?.refreshToken, client) }
                }
            }
        }

    /** Клиентский API кабинета. */
    val api: CabinetApi = KtorCabinetApi(http)

    /** Открывает сеанс с токенами [tokens] после входа. */
    suspend fun signIn(tokens: Tokens) {
        sessions.save(tokens)
        http.clearAuthTokens()
    }

    /** Удаляет сеанс с устройства: выход, удаление аккаунта или отказ в продлении. */
    suspend fun signOut() {
        sessions.clear()
        http.clearAuthTokens()
    }

    /**
     * Продлевает сеанс токеном [refreshToken] через [client]; `null` — продлить не удалось. Отказ сервера
     * (401 или бизнес-ошибка, кроме лимита запросов) удаляет сеанс.
     */
    private suspend fun refreshed(
        refreshToken: String?,
        client: HttpClient,
    ): BearerTokens? {
        if (refreshToken == null) {
            return null
        }
        return when (val result = KtorCabinetApi(client).mobileRefresh(ClientAppRefreshRequest(refreshToken))) {
            is ApiResult.Success -> {
                val tokens = Tokens(result.value.accessToken, result.value.refreshToken)
                sessions.save(tokens)
                BearerTokens(tokens.accessToken, tokens.refreshToken)
            }

            is ApiResult.Failure -> {
                val error = result.error
                if (error is ApiError.Unauthenticated || (error is ApiError.Business && error.status != TOO_MANY_REQUESTS)) {
                    sessions.clear()
                }
                null
            }
        }
    }

    private companion object {
        /** Лимит запросов nginx: сеанс может быть жив. */
        const val TOO_MANY_REQUESTS = 429
    }
}
