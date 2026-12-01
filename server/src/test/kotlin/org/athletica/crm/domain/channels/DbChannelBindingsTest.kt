package org.athletica.crm.domain.channels

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.MessagingFixture
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.storage.Transaction
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Тесты хранилища связок «адрес чата ↔ клиент» [DbChannelBindings]. */
class DbChannelBindingsTest {
    private val orgId = OrgId.new()
    private val integrationId = ChannelIntegrationId.new()
    private val clientId = ClientId.new()
    private val otherClientId = ClientId.new()
    private val bindings = DbChannelBindings()

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            MessagingFixture.insertOrg(orgId)
            MessagingFixture.insertClient(orgId, clientId)
            MessagingFixture.insertClient(orgId, otherClientId, "Другой")
            MessagingFixture.insertIntegration(orgId, id = integrationId)
        }
    }

    private suspend fun <T> inOrg(block: suspend context(RequestContext, Transaction) () -> T): T =
        run {
            TestPostgres.db.transaction {
                context(SystemContexts.forOrg(orgId)) { block() }
            }
        }

    @Test
    fun `повторная привязка адреса даёт CHAT_ALREADY_LINKED и не перепривязывает`() =
        runTest {
            inOrg { bindings.link(integrationId, clientId, "chat-1") }

            val result = assertFailsWith<AppError> { inOrg { bindings.link(integrationId, otherClientId, "chat-1") } }

            assertEquals("CHAT_ALREADY_LINKED", result.code)
            assertEquals(clientId.toString(), MessagingFixture.boundClient(integrationId, "chat-1"))
        }

    @Test
    fun `ответ клиенту с двумя чатами уходит в последний писавший`() =
        runTest {
            inOrg {
                bindings.link(integrationId, clientId, "chat-1")
                bindings.link(integrationId, clientId, "chat-2")
            }
            inOrg { bindings.touchInbound(integrationId, "chat-1") }
            inOrg { bindings.touchInbound(integrationId, "chat-2") }

            assertEquals("chat-2", inOrg { bindings.addressFor(integrationId, clientId) })

            inOrg { bindings.touchInbound(integrationId, "chat-1") }

            assertEquals("chat-1", inOrg { bindings.addressFor(integrationId, clientId) })
        }
}
