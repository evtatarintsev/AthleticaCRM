package org.athletica.crm.usecases.clientapp

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.clientapp.StubCallCheck
import org.athletica.crm.core.Lang
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.clientapp.auth.DbClientAppAccounts
import org.athletica.crm.domain.clientapp.auth.DbClientAppCodes
import org.athletica.crm.domain.clientapp.auth.DbClientAppSessions
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asStringOrNull
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant

/** Тесты входа в кабинет звонком ([ClientAppSignIn.requestCall] и [ClientAppSignIn.login] без кода). */
class ClientAppCallSignInTest {
    private val phone = "+7 903 123-45-67"
    private val t0 = Instant.parse("2026-11-30T10:00:00Z")
    private val calls = StubCallCheck()
    private val signIn =
        ClientAppSignIn(
            TestPostgres.db,
            DbClientAppCodes(),
            DbClientAppAccounts(),
            DbClientAppSessions(),
            calls,
            ClientAppFixture.billing(call = Money(100, Currency.RUB)),
            "v1",
            60.days,
        )

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    private suspend fun requestCall(rawPhone: String = phone, at: Instant = t0): CallRequest = signIn.requestCall(rawPhone, "203.0.113.7", Lang.RU, at)

    private suspend fun login(at: Instant, accepted: String? = "v1", rawPhone: String = phone): SignedIn = signIn.login(rawPhone, null, accepted, "Safari", null, Lang.RU, at)

    private inline fun codeOf(block: () -> Unit): String = assertFailsWith<AppError> { block() }.code

    /** Списания за вход в журналах балансов. */
    private suspend fun charges(): Int = TestPostgres.db.sql("SELECT count(*)::int AS n FROM org_balance_journal WHERE operation_type = 'login_verification'").firstOrNull { it.asInt("n") } ?: 0

    @Test
    fun `звонок для постороннего номера — номер для звонка, затем вход в пустой аккаунт без списаний`() =
        runTest {
            val started = assertIs<CallRequest.Started>(requestCall())
            assertEquals("78005008275", started.callPhone)
            assertEquals(5.minutes, started.expiresIn)
            assertEquals("203.0.113.7", calls.started.single().second)

            calls.status = CallCheckStatus.Confirmed
            login(t0 + 10.seconds)

            assertEquals(0, charges())
            val row = TestPostgres.db.sql("SELECT channel, outcome, used_at::text AS u FROM client_app_codes").firstOrNull { Triple(it.asString("channel"), it.asString("outcome"), it.asStringOrNull("u")) }
            assertEquals("CALL" to "SENT", row?.first to row?.second)
            assertTrue(row?.third != null)
        }

    @Test
    fun `номер не из России — звонок недоступен без обращения к провайдеру и без траты лимита`() =
        runTest {
            assertEquals("CLIENT_APP_CALL_UNAVAILABLE", codeOf { requestCall("+7 701 123-45-67") })
            assertTrue(calls.started.isEmpty())
            assertEquals(0, TestPostgres.db.sql("SELECT count(*)::int AS n FROM client_app_codes").firstOrNull { it.asInt("n") })
        }

    @Test
    fun `кривой номер — INVALID_PHONE без обращения к провайдеру и без траты лимита`() =
        runTest {
            listOf("+796343s14676", "+796343146").forEach { raw ->
                assertEquals("INVALID_PHONE", codeOf { requestCall(raw) })
                assertEquals("INVALID_PHONE", codeOf { login(t0, rawPhone = raw) })
            }
            assertTrue(calls.started.isEmpty())
            assertEquals(0, TestPostgres.db.sql("SELECT count(*)::int AS n FROM client_app_codes").firstOrNull { it.asInt("n") })
        }

    @Test
    fun `звонок не запустился — ошибка провайдера сохранена и учтена в лимите`() =
        runTest {
            calls.start = CallCheckStart.Failed("TIMEOUT")

            assertEquals("CLIENT_APP_CALL_UNAVAILABLE", codeOf { requestCall() })
            val row = TestPostgres.db.sql("SELECT outcome, failure_reason FROM client_app_codes").firstOrNull { it.asString("outcome") to it.asString("failure_reason") }
            assertEquals("PROVIDER_ERROR" to "TIMEOUT", row)
            assertIs<CallRequest.RateLimited>(requestCall(at = t0 + 20.seconds))
        }

    @Test
    fun `вход звонком — ждём звонка, провайдер не чаще раза в 2 секунды, затем вход и списание`() =
        runTest {
            ClientAppFixture.client(ClientAppFixture.org("Волна"), phone)
            requestCall()

            assertEquals("CLIENT_APP_CALL_PENDING", codeOf { login(t0 + 3.seconds) })
            assertEquals("CLIENT_APP_CALL_PENDING", codeOf { login(t0 + 4.seconds) })
            assertEquals(1, calls.statusRequests)

            calls.status = CallCheckStatus.Confirmed
            login(t0 + 6.seconds)
            assertEquals(2, calls.statusRequests)
            assertEquals(1, charges())
        }

    @Test
    fun `ошибка провайдера на статусе — ждём звонка, а не вход`() =
        runTest {
            requestCall()
            calls.status = CallCheckStatus.Failed("TIMEOUT")

            assertEquals("CLIENT_APP_CALL_PENDING", codeOf { login(t0 + 3.seconds) })
        }

    @Test
    fun `время вышло — CLIENT_APP_CODE_EXPIRED`() =
        runTest {
            requestCall()
            calls.status = CallCheckStatus.Confirmed

            assertEquals("CLIENT_APP_CODE_EXPIRED", codeOf { login(t0 + 6.minutes) })
            calls.status = CallCheckStatus.Expired
            requestCall(at = t0 + 7.minutes)
            assertEquals("CLIENT_APP_CODE_EXPIRED", codeOf { login(t0 + 7.minutes + 3.seconds) })
        }

    @Test
    fun `нужны условия — после согласия вход без нового звонка`() =
        runTest {
            requestCall()
            calls.status = CallCheckStatus.Confirmed

            assertEquals("CLIENT_APP_TERMS_REQUIRED", codeOf { login(t0 + 3.seconds, accepted = null) })
            calls.status = CallCheckStatus.Pending
            login(t0 + 4.seconds)
            assertEquals(1, calls.statusRequests)
        }

    @Test
    fun `повтор подтверждённой проверки — второго входа нет`() =
        runTest {
            requestCall()
            calls.status = CallCheckStatus.Confirmed

            login(t0 + 3.seconds)
            assertEquals("CLIENT_APP_CODE_EXPIRED", codeOf { login(t0 + 4.seconds) })
        }

    @Test
    fun `все организации номера в долгу — вход временно недоступен`() =
        runTest {
            ClientAppFixture.org("Волна").also { ClientAppFixture.client(it, phone) }.let { ClientAppFixture.balance(it, "-500.00") }
            requestCall()
            calls.status = CallCheckStatus.Confirmed

            assertEquals("CLIENT_APP_LOGIN_SUSPENDED", codeOf { login(t0 + 3.seconds) })
            assertEquals(0, charges())
        }
}
