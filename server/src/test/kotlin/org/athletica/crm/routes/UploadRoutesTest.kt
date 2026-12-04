package org.athletica.crm.routes

import io.ktor.client.request.forms.formData
import io.ktor.client.request.forms.submitFormWithBinaryData
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import org.athletica.crm.Di
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.UploadResponse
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

/** Маршруты загрузок: ответ со ссылкой на файл не кешируется браузером (openspec file-storage). */
class UploadRoutesTest {
    private lateinit var di: Di
    private val json = Json { ignoreUnknownKeys = true }

    @Before
    fun setUp() {
        TestPostgres.truncate()
        di = testDi()
    }

    @Test
    fun `сведения о загрузке идут с Cache-Control no-store`() =
        runTest {
            val user =
                di.database.transaction {
                    di.auth.signup(SignUp(testName("Acme"), testName("John"), "owner@example.com", "password123", "UTC", Currency.RUB), Lang.RU, clientIp = null)
                }
            val token = testJwtConfig.sessionAccessToken(user)
            testApplication {
                application { context(di) { configureServer() } }
                val uploaded =
                    client.submitFormWithBinaryData(
                        "/api/upload",
                        formData { append("file", byteArrayOf(0xFF.toByte(), 0xD8.toByte()), Headers.build { append(HttpHeaders.ContentDisposition, "filename=\"a.jpg\"") }) },
                    ) { header(HttpHeaders.Authorization, "Bearer $token") }
                assertEquals(HttpStatusCode.OK, uploaded.status, uploaded.bodyAsText())
                val id = json.decodeFromString<UploadResponse>(uploaded.bodyAsText()).id

                val info = client.get("/api/upload/info?id=${id.value}") { header(HttpHeaders.Authorization, "Bearer $token") }

                assertEquals(HttpStatusCode.OK, info.status, info.bodyAsText())
                assertEquals("no-store", info.headers[HttpHeaders.CacheControl])
            }
        }
}
