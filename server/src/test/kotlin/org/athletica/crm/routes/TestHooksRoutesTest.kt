package org.athletica.crm.routes

import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.Di
import org.athletica.crm.TestPostgres
import org.athletica.crm.configureServer
import org.athletica.crm.core.EmailAddress
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.subscription.CloseMode
import org.athletica.crm.core.subscription.CloseReason
import org.athletica.crm.domain.mail.DbEmailDispatcher
import org.athletica.crm.domain.mail.DbOrgEmails
import org.athletica.crm.domain.mail.Mailbox
import org.athletica.crm.domain.memberships.ActiveMembership
import org.athletica.crm.domain.memberships.ClosedMembership
import org.athletica.crm.domain.memberships.MembershipFixture
import org.athletica.crm.storage.asString
import org.athletica.crm.testDi
import org.athletica.infra.mail.Email
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.minutes
import kotlin.time.Instant

/** Тестовые маршруты стенда e2e: доступность по токену и дожим отложенных эффектов. */
class TestHooksRoutesTest {
    @Before
    fun setUp() = runTest { TestPostgres.truncate() }

    /** Статус `POST /api/test/drain` при токене сервера [serverToken] и заголовке запроса [headerToken]. */
    private fun drainStatus(
        serverToken: String,
        headerToken: String?,
    ): HttpStatusCode {
        var status: HttpStatusCode? = null
        testApplication {
            application { context(testDi(testHooksToken = serverToken)) { configureServer() } }
            status =
                client
                    .post("/api/test/drain") {
                        headerToken?.let { header(TEST_HOOKS_HEADER, it) }
                    }.status
        }
        return checkNotNull(status)
    }

    @Test
    fun `без токена на сервере маршрутов нет`() {
        assertEquals(HttpStatusCode.NotFound, drainStatus(serverToken = "", headerToken = ""))
    }

    @Test
    fun `неверный токен — 404`() {
        assertEquals(HttpStatusCode.NotFound, drainStatus(serverToken = "secret", headerToken = "wrong"))
        assertEquals(HttpStatusCode.NotFound, drainStatus(serverToken = "secret", headerToken = null))
    }

    @Test
    fun `верный токен — 200`() {
        assertEquals(HttpStatusCode.OK, drainStatus(serverToken = "secret", headerToken = "secret"))
    }

    @Test
    fun `письмо в очереди после дожима отправлено`() =
        runTest {
            val orgId = OrgId.new()
            val emails = DbOrgEmails()
            val sent = mutableListOf<Email>()
            val mailbox =
                object : Mailbox {
                    override suspend fun send(email: Email) {
                        sent += email
                    }
                }
            TestPostgres.db.transaction {
                sql("INSERT INTO organizations (id, name) VALUES (:id, 'Drain test')").bind("id", orgId).execute()
                context(SystemContexts.forOrg(orgId)) {
                    emails.schedule(listOf(EmailAddress("owner@example.com")), "Welcome", "Text", "<p>Text</p>")
                }
            }

            testDi(emailDispatcher = DbEmailDispatcher(TestPostgres.db, emails, mailbox)).drainOutbox()

            assertEquals(listOf("Welcome"), sent.map { it.subject.value })
            val status = TestPostgres.db.sql("SELECT status FROM org_emails").firstOrNull { it.asString("status") }
            assertEquals("SENT", status)
        }

    /** Отправляет `POST /api/test/[path]` с телом [body] на сервер [di] с верным токеном; статус и тело ответа. */
    private fun hook(
        di: Di,
        path: String,
        body: String,
    ): Pair<HttpStatusCode, String> {
        var result: Pair<HttpStatusCode, String>? = null
        testApplication {
            application { context(di) { configureServer() } }
            val response =
                client.post("/api/test/$path") {
                    header(TEST_HOOKS_HEADER, "secret")
                    contentType(ContentType.Application.Json)
                    setBody(body)
                }
            result = response.status to response.bodyAsText()
        }
        return checkNotNull(result)
    }

    @Test
    fun `часы стенда переводятся вперёд, назад — отказ`() {
        val di = testDi(testHooksToken = "secret")
        val target = Instant.parse("2030-02-01T09:00:00Z")

        assertEquals(HttpStatusCode.OK, hook(di, "clock", """{"now":"$target"}""").first)
        assertTrue(di.clock.now() >= target)
        assertTrue(di.clock.now() < target + 1.minutes)

        val (status, body) = hook(di, "clock", """{"now":"2030-01-31T09:00:00Z"}""")
        assertEquals(HttpStatusCode.BadRequest, status)
        assertContains(body, "TEST_CLOCK_BACKWARDS")
        assertTrue(di.clock.now() >= target)
    }

    @Test
    fun `неизвестная фоновая задача — ошибка`() {
        val (status, body) = hook(testDi(testHooksToken = "secret"), "jobs/run", """{"job":"nope"}""")
        assertEquals(HttpStatusCode.BadRequest, status)
        assertContains(body, "TEST_JOB_UNKNOWN")
    }

    @Test
    fun `один проход абонементов через хук равен проходу по расписанию`() =
        runTest {
            val fixture = MembershipFixture()
            fixture.setUp()
            val issued = fixture.issue(fixture.insertClient(), closeMode = CloseMode.ON_EXPIRY)
            val di = testDi(testHooksToken = "secret", clock = fixture.clock)

            fixture.at(LocalDate(2026, 11, 15))
            assertEquals(HttpStatusCode.OK, hook(di, "jobs/run", """{"job":"memberships"}""").first)
            assertIs<ActiveMembership>(fixture.reload(issued.id))

            fixture.at(LocalDate(2026, 11, 16))
            assertEquals(HttpStatusCode.OK, hook(di, "jobs/run", """{"job":"memberships"}""").first)
            assertEquals(CloseReason.EXPIRY, assertIs<ClosedMembership>(fixture.reload(issued.id)).closeReason)
        }

    @Test
    fun `проходы журналов и расписания через хук выполняются`() {
        val di = testDi(testHooksToken = "secret")
        listOf("overdue-journals", "schedule-sync").forEach {
            assertEquals(HttpStatusCode.OK, hook(di, "jobs/run", """{"job":"$it"}""").first, it)
        }
    }
}
