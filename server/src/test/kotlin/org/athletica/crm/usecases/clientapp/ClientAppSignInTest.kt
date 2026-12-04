package org.athletica.crm.usecases.clientapp

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.clientapp.StubCallCheck
import org.athletica.crm.core.Lang
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.clientapp.auth.CodeIssue
import org.athletica.crm.domain.clientapp.auth.DbClientAppAccounts
import org.athletica.crm.domain.clientapp.auth.DbClientAppCodes
import org.athletica.crm.domain.clientapp.auth.DbClientAppSessions
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.time.Clock
import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.seconds

/** Тесты входа в кабинет по коду ([ClientAppSignIn]): одинаковый ответ, условия и попытки. */
class ClientAppSignInTest {
    private val phone = "+7 903 123-45-67"

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Вход с текущей версией условий [terms]. */
    private fun signIn(terms: String = "v2") = ClientAppSignIn(TestPostgres.db, DbClientAppCodes(), DbClientAppAccounts(), DbClientAppSessions(), StubCallCheck(), ClientAppFixture.billing(), terms, 60.days)

    /** Выпускает код на [phone] номер [rawPhone]. */
    private suspend fun issued(rawPhone: String = phone, sign: ClientAppSignIn = signIn()): CodeIssue.Issued = assertIs<CodeIssue.Issued>(sign.requestCode(rawPhone, Lang.RU, Clock.System.now()))

    /** Входит с кодом [code] и принятой версией [accepted]. */
    private suspend fun login(code: String, accepted: String?, sign: ClientAppSignIn = signIn()): SignedIn = sign.login(phone, code, accepted, "Safari", null, Lang.RU, Clock.System.now())

    /** Попытки, потраченные на последний код. */
    private suspend fun attempts(): Int = checkNotNull(TestPostgres.db.sql("SELECT attempts FROM client_app_codes ORDER BY created_at DESC LIMIT 1").firstOrNull { it.asInt("attempts") })

    @Test
    fun `ответ для постороннего и приглашённого номера одинаков`() =
        runTest {
            ClientAppFixture.client(ClientAppFixture.org("Динамо"), phone)

            val invited = issued()
            val stranger = issued("+7 999 000-00-00")

            assertEquals(invited.retryAfter, stranger.retryAfter)
            assertEquals(60.seconds, invited.retryAfter)
        }

    @Test
    fun `без верного кода наличие аккаунта и версия условий не раскрываются, лимит попыток сохраняется`() =
        runTest {
            listOf(null, "v1", "v2").forEach { version ->
                TestPostgres.truncate()
                if (version != null) {
                    TestPostgres.db.transaction {
                        DbClientAppAccounts().new(checkNotNull(PhoneDigits.from(phone)), version, Clock.System.now())
                    }
                }
                assertEquals("CLIENT_APP_CODE_EXPIRED", assertFailsWith<AppError> { login("000000", accepted = null) }.code)
                val code = issued().code.value
                val wrong = if (code == "000000") "111111" else "000000"
                repeat(5) {
                    assertEquals("CLIENT_APP_CODE_WRONG", assertFailsWith<AppError> { login(wrong, accepted = null) }.code)
                }
                assertEquals(5, attempts())
                assertEquals("CLIENT_APP_CODE_EXPIRED", assertFailsWith<AppError> { login(code, accepted = null) }.code)
            }
        }

    @Test
    fun `первый вход требует условий и не тратит попытку`() =
        runTest {
            val code = issued().code.value

            assertEquals("CLIENT_APP_TERMS_REQUIRED", assertFailsWith<AppError> { login(code, accepted = null) }.code)
            assertEquals("CLIENT_APP_TERMS_REQUIRED", assertFailsWith<AppError> { login(code, accepted = null) }.code)
            assertEquals(0, attempts())

            login(code, accepted = "v2")
            val version = TestPostgres.db.sql("SELECT terms_version FROM client_app_accounts").firstOrNull { it.asString("terms_version") }
            assertEquals("v2", version)
        }

    @Test
    fun `новая версия условий требует принятия, хотя прежняя принята`() =
        runTest {
            login(issued(sign = signIn("v1")).code.value, accepted = "v1", sign = signIn("v1"))
            TestPostgres.db.sql("UPDATE client_app_codes SET created_at = created_at - interval '2 minutes'").execute()

            val code = issued().code.value
            assertEquals("CLIENT_APP_TERMS_REQUIRED", assertFailsWith<AppError> { login(code, accepted = "v1") }.code)
            login(code, accepted = "v2")
        }

    @Test
    fun `принятые условия повторно не спрашиваются, неверный код тратит попытку`() =
        runTest {
            login(issued().code.value, accepted = "v2")
            TestPostgres.db.sql("UPDATE client_app_codes SET created_at = created_at - interval '2 minutes'").execute()
            val code = issued().code.value

            val wrong = if (code == "000000") "111111" else "000000"
            assertEquals("CLIENT_APP_CODE_WRONG", assertFailsWith<AppError> { login(wrong, accepted = null) }.code)
            assertEquals(1, attempts())
            login(code, accepted = null)
        }

    @Test
    fun `тот же номер в другом формате — тот же аккаунт`() =
        runTest {
            val first = login(issued().code.value, accepted = "v2")
            TestPostgres.db.sql("UPDATE client_app_codes SET created_at = created_at - interval '2 minutes'").execute()
            val code = issued("89031234567").code.value

            val second = login(code, accepted = null)
            assertEquals(first.accountId, second.accountId)
        }

    @Test
    fun `сеанс, оставшийся у удалённого аккаунта после гонки со входом, не действует`() =
        runTest {
            val signedIn = login(issued().code.value, accepted = "v2")
            TestPostgres.db.transaction { DbClientAppAccounts().delete(signedIn.accountId, Clock.System.now()) }

            val active = TestPostgres.db.transaction { DbClientAppSessions().isActive(signedIn.session.id, signedIn.accountId) }
            assertEquals(false, active)
            val refreshed = assertFailsWith<AppError> { signIn().refresh(signedIn.accountId, signedIn.session.id, signedIn.session.refreshJti, null, Clock.System.now()) }
            refreshed
        }

    @Test
    fun `кривой номер — INVALID_PHONE на код и вход без траты лимита, номер с оформлением принимается`() =
        runTest {
            listOf("+796343s14676", "+796343146", "1234567890123456", "abc").forEach { raw ->
                val requested = assertFailsWith<AppError> { signIn().requestCode(raw, Lang.RU, Clock.System.now()) }
                assertEquals("INVALID_PHONE", requested.code)
                assertEquals("Проверьте номер телефона", requested.message)
                val loggedIn = assertFailsWith<AppError> { signIn().login(raw, "000000", null, "Safari", null, Lang.RU, Clock.System.now()) }
                assertEquals("INVALID_PHONE", loggedIn.code)
            }
            assertEquals(0, TestPostgres.db.sql("SELECT count(*)::int AS n FROM client_app_codes").firstOrNull { it.asInt("n") })

            issued("8 (963) 431-46-76")
        }
}
