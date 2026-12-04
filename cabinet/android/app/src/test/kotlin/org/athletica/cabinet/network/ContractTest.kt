package org.athletica.cabinet.network

import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppMovedFromSchema
import org.athletica.cabinet.api.generated.ClientId
import org.athletica.cabinet.api.generated.Currency
import org.athletica.cabinet.api.generated.LedgerKind
import org.athletica.cabinet.api.generated.MedicalCertificateStateSchemaValid
import org.athletica.cabinet.api.generated.Money
import org.athletica.cabinet.api.generated.OrgId
import org.athletica.cabinet.session.FakeCipher
import org.athletica.cabinet.session.SessionStore
import org.athletica.cabinet.session.testDataStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.time.Instant

/** Разбор ответов сервера сгенерированным контрактом: фикстуры — JSON в том виде, как его отдаёт сервер. */
class ContractTest {
    private val org = OrgId("0190a000-0000-7000-8000-000000000001")
    private val client = ClientId("0190a000-0000-7000-8000-000000000002")

    /** Значение ответа [call] на фикстуру [name]. */
    private suspend fun <T> TestScope.decoded(
        name: String,
        call: suspend CabinetApi.() -> ApiResult<T>,
    ): T {
        val body = checkNotNull(javaClass.getResource("/fixtures/$name.json")).readText()
        val engine = MockEngine { respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json")) }
        val sessions = SessionStore(testDataStore(backgroundScope), FakeCipher())
        return assertIs<ApiResult.Success<T>>(CabinetClient(engine, "http://test/api/", "test", { "ru" }, sessions).api.call()).value
    }

    @Test
    fun profiles() =
        runTest {
            val profiles = decoded("profiles") { profiles() }

            assertEquals(2, profiles.profiles.size)
            assertEquals(org, profiles.profiles[0].orgId)
            assertEquals("Маша Иванова", profiles.profiles[1].clientName)
            assertEquals(1, profiles.newInvitations)
        }

    @Test
    fun `расписание с новым полем сервера`() =
        runTest {
            val schedule = decoded("schedule") { schedule(org, client) }

            val session = schedule.sessions.single()
            assertEquals(LocalDate(2026, 11, 16), schedule.weekStart)
            assertEquals(LocalTime(18, 0), session.startTime)
            assertEquals(ClientAppMovedFromSchema(LocalDate(2026, 11, 19), LocalTime(17, 0)), session.movedFrom)
            assertEquals(Instant.parse("2026-11-18T09:15:30.123456Z"), session.absenceNoticeAt)
            assertNull(schedule.next)
        }

    @Test
    fun balance() =
        runTest {
            val balance = decoded("balance") { balance(org, client) }

            assertEquals(Money(-120_050, Currency.RUB), balance.balance)
            assertEquals(listOf(LedgerKind.PAYMENT, LedgerKind.ADJUSTMENT), balance.entries.map { it.kind })
        }

    @Test
    fun `справка — вариант по полю type`() =
        runTest {
            val certificate = decoded("medical-certificate") { medicalCertificate(org, client) }.certificate

            assertEquals(MedicalCertificateStateSchemaValid(LocalDate(2027, 5, 1), false), certificate?.state)
            assertEquals("x.pdf", certificate?.pendingDocument?.originalName)
        }
}
