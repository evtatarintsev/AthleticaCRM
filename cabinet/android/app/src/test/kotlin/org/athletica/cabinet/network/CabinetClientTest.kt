package org.athletica.cabinet.network

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.session.FakeCipher
import org.athletica.cabinet.session.SessionStore
import org.athletica.cabinet.session.Tokens
import org.athletica.cabinet.session.testDataStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull

/** Ответ профилей с полем, которого нет в контракте. */
private const val PROFILES = """{"profiles":[],"newInvitations":0,"addedLater":true}"""

class CabinetClientTest {
    /** Запросы, которые получил движок. */
    private val requests = mutableListOf<HttpRequestData>()

    /** Клиент над [sessions], отвечающий по очереди ответами [responses]. */
    private fun client(
        sessions: SessionStore,
        vararg responses: MockRequestHandleScope.(HttpRequestData) -> HttpResponseData,
    ): CabinetClient {
        val queue = ArrayDeque(responses.toList())
        val engine =
            MockEngine { request ->
                requests += request
                queue.removeFirst()(request)
            }
        return CabinetClient(engine, "http://test/api/", "Athletica/0.1.0 (Android 16; Pixel)", { "en" }, sessions)
    }

    private fun MockRequestHandleScope.json(
        body: String,
        status: HttpStatusCode = HttpStatusCode.OK,
    ) = respond(body, status, headersOf(HttpHeaders.ContentType, "application/json"))

    /** 401 сервера: текст без `WWW-Authenticate`, как отвечает StatusPages. */
    private fun MockRequestHandleScope.unauthorized() = respond("Unauthorized", HttpStatusCode.Unauthorized)

    private fun paths() = requests.map { it.url.encodedPath }

    private fun bearers() = requests.map { it.headers[HttpHeaders.Authorization] }

    @Test
    fun `401 без WWW-Authenticate — refresh и повтор запроса`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            sessions.save(Tokens("a1", "r1"))
            val client =
                client(
                    sessions,
                    { unauthorized() },
                    { json("""{"accessToken":"a2","refreshToken":"r2"}""") },
                    { json(PROFILES) },
                )

            val result = client.api.profiles()

            assertIs<ApiResult.Success<*>>(result)
            assertEquals(listOf("/api/client-app/profiles", "/api/client-app/auth/mobile/refresh", "/api/client-app/profiles"), paths())
            assertEquals(listOf("Bearer a1", null, "Bearer a2"), bearers())
            assertEquals(Tokens("a2", "r2"), sessions.current())
            assertEquals("Athletica/0.1.0 (Android 16; Pixel)", requests.first().headers[HttpHeaders.UserAgent])
            assertEquals("en", requests.first().headers[HttpHeaders.AcceptLanguage])
        }

    @Test
    fun `отказ в продлении удаляет сеанс`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            sessions.save(Tokens("a1", "r1"))
            val client = client(sessions, { unauthorized() }, { unauthorized() })

            val result = client.api.profiles()

            assertEquals(ApiResult.Failure(ApiError.Unauthenticated), result)
            assertEquals(listOf("/api/client-app/profiles", "/api/client-app/auth/mobile/refresh"), paths())
            assertNull(sessions.current())
        }

    @Test
    fun `сбой сети при продлении сеанс не трогает`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            sessions.save(Tokens("a1", "r1"))
            val client = client(sessions, { unauthorized() }, { json("", HttpStatusCode.BadGateway) })

            client.api.profiles()

            assertEquals(Tokens("a1", "r1"), sessions.current())
        }

    @Test
    fun `выход, затем вход — запрос идёт с новым токеном`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            sessions.save(Tokens("a1", "r1"))
            val client = client(sessions, { json(PROFILES) }, { json(PROFILES) })
            client.api.profiles()

            client.signOut()
            client.signIn(Tokens("b1", "s1"))
            client.api.profiles()

            assertEquals(listOf("Bearer a1", "Bearer b1"), bearers())
        }

    @Test
    fun `бизнес-ошибка отдаёт код и сообщение`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            val client =
                client(sessions, { json("""{"code":"CLIENT_APP_CODE_INVALID","message":"Неверный код","fields":null}""", HttpStatusCode.BadRequest) })

            val result = client.api.profiles()

            assertEquals(ApiResult.Failure(ApiError.Business(400, "CLIENT_APP_CODE_INVALID", "Неверный код")), result)
        }

    @Test
    fun `вход без токена и без продления сеанса на 401`() =
        runTest {
            val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
            sessions.save(Tokens("a1", "r1"))
            val client = client(sessions, { unauthorized() })

            val result = client.api.privacyPolicy()

            assertEquals(ApiResult.Failure(ApiError.Unauthenticated), result)
            assertEquals(listOf(null), bearers())
            assertEquals(Tokens("a1", "r1"), sessions.current())
        }
}
