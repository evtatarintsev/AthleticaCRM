package org.athletica.crm.routes

import arrow.core.Either
import arrow.core.raise.context.either
import io.ktor.client.request.forms.formData
import io.ktor.client.request.forms.submitFormWithBinaryData
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import org.athletica.crm.Di
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.schemas.clients.ClientDetailResponse
import org.athletica.crm.api.schemas.medicalcertificates.ClientAppMedicalCertificateResponse
import org.athletica.crm.api.schemas.medicalcertificates.MissingMedicalCertificateState
import org.athletica.crm.api.schemas.medicalcertificates.ValidMedicalCertificateState
import org.athletica.crm.api.schemas.upload.UploadResponse
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.configureServer
import org.athletica.crm.core.Lang
import org.athletica.crm.core.auth.AuthenticatedUser
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.auth.SignUp
import org.athletica.crm.medicalcertificates.MedicalCertificateFixture
import org.athletica.crm.sessionAccessToken
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.testDi
import org.athletica.crm.testJwtConfig
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Duration.Companion.days

/** Маршруты справок: карточка клиента, загрузка сотрудника, настройка и загрузка из кабинета. */
class MedicalCertificateRoutesTest {
    private lateinit var di: Di
    private val json = Json { ignoreUnknownKeys = true }
    private val jpeg = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte(), 0x01)

    @Before
    fun setUp() {
        TestPostgres.truncate()
        di = testDi()
    }

    /** Владелец новой организации. */
    private suspend fun owner(): AuthenticatedUser {
        val result =
            either {
                di.database.transaction {
                    di.auth.signup(
                        SignUp(testName("Acme"), testName("John"), "owner@example.com", "password123", "UTC", Currency.RUB),
                        lang = Lang.RU,
                        clientIp = null,
                    )
                }
            }
        return assertIs<Either.Right<AuthenticatedUser>>(result).value
    }

    private suspend fun ApplicationTestBuilder.postJson(path: String, token: String, body: String): HttpResponse =
        client.post("/api$path") {
            header(HttpHeaders.Authorization, "Bearer $token")
            contentType(ContentType.Application.Json)
            setBody(body)
        }

    private suspend fun ApplicationTestBuilder.detail(token: String, clientId: ClientId): ClientDetailResponse = json.decodeFromString(client.get("/api/clients/detail?id=${clientId.value}") { header(HttpHeaders.Authorization, "Bearer $token") }.bodyAsText())

    /** Multipart-загрузка [bytes] как файла [name] на [path] с полями [fields]. */
    private suspend fun ApplicationTestBuilder.upload(
        path: String,
        token: String,
        bytes: ByteArray,
        name: String,
        fields: Map<String, String> = emptyMap(),
    ): HttpResponse =
        client.submitFormWithBinaryData(
            "/api$path",
            formData {
                fields.forEach { (key, value) -> append(key, value) }
                append("file", bytes, Headers.build { append(HttpHeaders.ContentDisposition, "filename=\"$name\"") })
            },
        ) { header(HttpHeaders.Authorization, "Bearer $token") }

    @Test
    fun `карточка без справки в новой организации, справка после включения и загрузка сотрудника пишет автора`() =
        runTest {
            val user = owner()
            val token = testJwtConfig.sessionAccessToken(user)
            val clientId = orThrow { ClientAppFixture.client(user.orgId, "+7 900 000-00-01", status = null) }
            testApplication {
                application { context(di) { configureServer() } }

                assertNull(detail(token, clientId).medicalCertificate)

                assertEquals(HttpStatusCode.OK, postJson("/org/medical-certificates/update", token, """{"enabled":true}""").status)
                assertEquals(MissingMedicalCertificateState, assertNotNull(detail(token, clientId).medicalCertificate).state)

                val uploaded = upload("/upload", token, jpeg, "a.jpg")
                assertEquals(HttpStatusCode.OK, uploaded.status, uploaded.bodyAsText())
                val file = json.decodeFromString<UploadResponse>(uploaded.bodyAsText())
                val byEmployee =
                    orThrow {
                        TestPostgres.db.sql("SELECT uploaded_by IS NOT NULL AND uploaded_by_client_account IS NULL AS ok FROM uploads WHERE id = :id")
                            .bind("id", file.id).firstOrNull { it.asBoolean("ok") }
                    }
                assertEquals(true, byEmployee)

                val until = Clock.System.now().plus(400.days).toString().take(10)
                val set = postJson("/clients/medical-certificate/set", token, """{"clientId":"${clientId.value}","validUntil":"$until","uploadId":"${file.id.value}"}""")
                assertEquals(HttpStatusCode.OK, set.status, set.bodyAsText())
                val certificate = assertNotNull(detail(token, clientId).medicalCertificate)
                assertEquals(ValidMedicalCertificateState(LocalDate.parse(until), false), certificate.state)
                assertEquals(file.id, certificate.document?.id)
            }
        }

    /** Подписанный access-токен кабинета для аккаунта [account]. */
    private suspend fun cabinetToken(account: ClientAppAccountId): String =
        orThrow {
            val session = di.database.transaction { di.clientAppSessions.new(account, "test", Clock.System.now(), Clock.System.now() - 30.days) }
            di.clientAppJwtConfig.accessToken(account, session)
        }

    @Test
    fun `кабинет — загрузка фото, отказ zip и файла больше 10 МБ`() =
        runTest {
            val (orgId, clientId, account) = orThrow { MedicalCertificateFixture.cabinetClient("+7 903 123-45-67") }
            val token = cabinetToken(account)
            val profile = mapOf("orgId" to orgId.value.toString(), "clientId" to clientId.value.toString())
            testApplication {
                application { context(di) { configureServer() } }

                val zip = upload("/client-app/medical-certificate/upload", token, byteArrayOf(0x50, 0x4B, 0x03, 0x04), "a.zip", profile)
                assertTrue(zip.bodyAsText().contains("INVALID_FILE"), zip.bodyAsText())
                val large = upload("/client-app/medical-certificate/upload", token, jpeg + ByteArray(11 * 1024 * 1024), "big.jpg", profile)
                assertTrue(large.bodyAsText().contains("INVALID_FILE"), large.bodyAsText())
                assertNull(orThrow { MedicalCertificateFixture.stored(clientId) })

                val foreign = upload("/client-app/medical-certificate/upload", token, jpeg, "a.jpg", profile + ("clientId" to ClientId.new().value.toString()))
                assertTrue(foreign.bodyAsText().contains("CLIENT_NOT_FOUND"), foreign.bodyAsText())

                val ok = upload("/client-app/medical-certificate/upload", token, jpeg, "a.jpg", profile)
                assertEquals(HttpStatusCode.OK, ok.status, ok.bodyAsText())

                val read =
                    client.get("/api/client-app/medical-certificate?orgId=${orgId.value}&clientId=${clientId.value}") { header(HttpHeaders.Authorization, "Bearer $token") }
                val certificate = assertNotNull(json.decodeFromString<ClientAppMedicalCertificateResponse>(read.bodyAsText()).certificate)
                assertEquals(MissingMedicalCertificateState, certificate.state)
                assertNotNull(certificate.pendingDocument)
            }
        }
}
