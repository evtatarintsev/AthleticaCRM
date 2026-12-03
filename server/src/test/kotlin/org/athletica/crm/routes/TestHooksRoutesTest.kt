package org.athletica.crm.routes

import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.configureServer
import org.athletica.crm.core.EmailAddress
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.domain.mail.DbEmailDispatcher
import org.athletica.crm.domain.mail.DbOrgEmails
import org.athletica.crm.domain.mail.Mailbox
import org.athletica.crm.storage.asString
import org.athletica.crm.testDi
import org.athletica.infra.mail.Email
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals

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
}
