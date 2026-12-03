package org.athletica.crm.help

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import org.athletica.crm.Di
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.HelpArticleResponse
import org.athletica.crm.api.generated.models.HelpListResponse
import org.athletica.crm.configureServer
import org.athletica.crm.core.Lang
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.auth.SignUp
import org.athletica.crm.sessionAccessToken
import org.athletica.crm.testDi
import org.athletica.crm.testJwtConfig
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Маршруты справки: оглавление и статья на языке сотрудника, аутентификация, неизвестная статья. */
class HelpRoutesTest {
    private lateinit var di: Di
    private val json = Json { ignoreUnknownKeys = true }

    @Before
    fun setUp() {
        TestPostgres.truncate()
        di = testDi()
    }

    /** Токен владельца новой организации. */
    private suspend fun ownerToken(): String {
        val result =
            di.database.transaction {
                di.auth.signup(
                    SignUp(
                        companyName = testName("Acme"),
                        userName = testName("Owner"),
                        login = "help@example.com",
                        password = "password123",
                        timezone = "UTC",
                        currency = Currency.RUB,
                    ),
                    lang = Lang.RU,
                    clientIp = null,
                )
            }
        return testJwtConfig.sessionAccessToken(result)
    }

    /** Ответ на GET [path] с токеном [token] и языком [lang]. */
    private suspend fun ApplicationTestBuilder.get(
        path: String,
        token: String?,
        lang: String = "ru",
    ): HttpResponse =
        client.get(path) {
            token?.let { header(HttpHeaders.Authorization, "Bearer $it") }
            header(HttpHeaders.AcceptLanguage, lang)
        }

    @Test
    fun `оглавление и статья на языке сотрудника`() =
        runTest {
            val token = ownerToken()
            testApplication {
                application { context(di) { configureServer() } }
                Lang.entries.forEach { lang ->
                    val list = get("/api/help/list", token, lang.code)
                    assertEquals(HttpStatusCode.OK, list.status, list.bodyAsText())
                    val expected = di.helpArticles.contents(lang)
                    assertEquals(expected.map { it.title }, json.decodeFromString<HelpListResponse>(list.bodyAsText()).sections.map { it.title })

                    val first = expected.first().articles.first()
                    val article = get("/api/help/article?id=${first.id}", token, lang.code)
                    assertEquals(HttpStatusCode.OK, article.status, article.bodyAsText())
                    assertEquals(
                        HelpArticleResponse(first.id, first.title, first.section, first.markdown),
                        json.decodeFromString<HelpArticleResponse>(article.bodyAsText()),
                    )
                }
            }
        }

    @Test
    fun `без сессии — 401`() =
        testApplication {
            application { context(di) { configureServer() } }
            assertEquals(HttpStatusCode.Unauthorized, get("/api/help/list", null).status)
            assertEquals(HttpStatusCode.Unauthorized, get("/api/help/article?id=client-create", null).status)
        }

    @Test
    fun `неизвестная статья — HELP_ARTICLE_NOT_FOUND`() =
        runTest {
            val token = ownerToken()
            testApplication {
                application { context(di) { configureServer() } }
                val response = get("/api/help/article?id=no-such-article", token)
                assertEquals(HttpStatusCode.BadRequest, response.status)
                assertTrue(response.bodyAsText().contains("HELP_ARTICLE_NOT_FOUND"))
            }
        }
}
