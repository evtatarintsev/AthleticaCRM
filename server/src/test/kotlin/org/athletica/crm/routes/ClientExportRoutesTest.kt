package org.athletica.crm.routes

import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.LoginResponse
import org.athletica.crm.configureServer
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.auth.SignUp
import org.athletica.crm.sessionAccessToken
import org.athletica.crm.testDi
import org.athletica.crm.testJwtConfig
import org.athletica.crm.testName
import org.dhatim.fastexcel.reader.CellType
import org.dhatim.fastexcel.reader.ReadableWorkbook
import java.math.BigDecimal
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Выгрузка клиентов: CSV экранирует текст, xlsx — настоящая книга с числовым балансом;
 * колонку баланса выгружают только с правом на баланс клиентов.
 */
class ClientExportRoutesTest {
    @Test
    fun `клиенты выгружаются в CSV и xlsx`() =
        runTest {
            TestPostgres.truncate()
            val di = testDi()
            val owner =
                run {
                    di.database.transaction {
                        di.auth.signup(
                            SignUp(
                                companyName = testName("Acme"),
                                userName = testName("John"),
                                login = "owner@example.com",
                                password = "password123",
                                timezone = "UTC",
                                currency = Currency.RUB,
                            ),
                            lang = Lang.RU,
                            clientIp = null,
                        )
                    }
                }
            val token = testJwtConfig.sessionAccessToken(owner)
            testApplication {
                application { context(di) { configureServer() } }
                val created =
                    client.post("/api/clients/create") {
                        header(HttpHeaders.Authorization, "Bearer $token")
                        contentType(ContentType.Application.Json)
                        setBody("""{"id":"${ClientId.new()}","name":"=Иванов, Пётр","gender":"MALE"}""")
                    }
                assertEquals(HttpStatusCode.OK, created.status, created.bodyAsText())

                val body = """{"fields":["gender","balance"]}"""
                val csv =
                    client.post("/api/clients/export") {
                        header(HttpHeaders.Authorization, "Bearer $token")
                        contentType(ContentType.Application.Json)
                        setBody(body)
                    }
                assertEquals(HttpStatusCode.OK, csv.status)
                assertTrue(csv.headers[HttpHeaders.ContentDisposition].orEmpty().contains("clients.csv"))
                val lines = csv.bodyAsText().removePrefix("\uFEFF").trim().lines()
                assertEquals(listOf("Имя,Пол,Баланс", "\"'=Иванов, Пётр\",М,0.00"), lines)

                val xlsx =
                    client.post("/api/clients/export?format=xlsx") {
                        header(HttpHeaders.Authorization, "Bearer $token")
                        contentType(ContentType.Application.Json)
                        setBody(body)
                    }
                assertEquals(HttpStatusCode.OK, xlsx.status)
                assertTrue(xlsx.headers[HttpHeaders.ContentType].orEmpty().startsWith("application/vnd.openxmlformats"))
                ReadableWorkbook(xlsx.bodyAsBytes().inputStream()).use { workbook ->
                    val rows = workbook.firstSheet.read()
                    assertEquals("=Иванов, Пётр", rows[1].getCell(0).asString())
                    assertEquals(CellType.NUMBER, rows[1].getCell(2).type)
                    assertEquals(0, BigDecimal.ZERO.compareTo(rows[1].getCell(2).asNumber()))
                }
            }
        }

    @Test
    fun `баланс без права на баланс клиентов не выгружается`() =
        runTest {
            TestPostgres.truncate()
            val di = testDi()
            val owner =
                run {
                    di.database.transaction {
                        di.auth.signup(
                            SignUp(
                                companyName = testName("Acme"),
                                userName = testName("John"),
                                login = "owner@example.com",
                                password = "password123",
                                timezone = "UTC",
                                currency = Currency.RUB,
                            ),
                            lang = Lang.RU,
                            clientIp = null,
                        )
                    }
                }
            val ownerToken = testJwtConfig.sessionAccessToken(owner)
            testApplication {
                application { context(di) { configureServer() } }
                val employeeId = EmployeeId.new()
                listOf(
                    "employees/create" to """{"id":"$employeeId","name":"Анна"}""",
                    "employees/send-access" to """{"employeeId":"$employeeId","email":"anna@example.com","password":"password123"}""",
                ).forEach { (path, body) ->
                    val response =
                        client.post("/api/$path") {
                            header(HttpHeaders.Authorization, "Bearer $ownerToken")
                            contentType(ContentType.Application.Json)
                            setBody(body)
                        }
                    assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
                }
                val login =
                    client.post("/api/auth/login") {
                        contentType(ContentType.Application.Json)
                        setBody("""{"username":"anna@example.com","password":"password123","branchId":"${owner.branchId}"}""")
                    }
                assertEquals(HttpStatusCode.OK, login.status, login.bodyAsText())
                val token = Json { ignoreUnknownKeys = true }.decodeFromString<LoginResponse>(login.bodyAsText()).accessToken

                suspend fun export(fields: String) =
                    client.post("/api/clients/export") {
                        header(HttpHeaders.Authorization, "Bearer $token")
                        contentType(ContentType.Application.Json)
                        setBody("""{"fields":$fields}""")
                    }
                val denied = export("""["gender","balance"]""")
                assertEquals(HttpStatusCode.BadRequest, denied.status)
                assertContains(denied.bodyAsText(), "PERMISSION_DENIED")
                assertEquals(HttpStatusCode.OK, export("""["gender"]""").status)
            }
        }
}
