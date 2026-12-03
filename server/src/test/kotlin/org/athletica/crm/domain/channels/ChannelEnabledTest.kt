package org.athletica.crm.domain.channels

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.MessagingFixture
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asBoolean
import org.athletica.infra.messaging.ProviderChannelTransports
import org.athletica.infra.messaging.smsaero.smsAeroTestApi
import org.athletica.infra.messaging.telegram.telegramTestApi
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock

/** Тесты включения и выключения интеграции [DbChannelIntegrations.setEnabled]. */
class ChannelEnabledTest {
    private val orgId = OrgId.new()
    private val otherOrgId = OrgId.new()
    private val integrations =
        DbChannelIntegrations(ProviderChannelTransports(telegramTestApi { error("Bot API не вызывается") }, smsAeroTestApi { error("SMS Aero не вызывается") }), DbClientContacts(Clock.System), DbChannelBindings())

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            MessagingFixture.insertOrg(orgId)
            MessagingFixture.insertOrg(otherOrgId, "Other")
        }
    }

    private suspend fun setEnabled(org: OrgId, id: ChannelIntegrationId, enabled: Boolean): Unit =
        run {
            TestPostgres.db.transaction {
                context(employeeContext(orgId = org)) {
                    integrations.setEnabled(id, enabled)
                }
            }
        }

    private suspend fun enabled(id: ChannelIntegrationId): Boolean =
        run {
            TestPostgres.db.sql("SELECT enabled FROM channel_integrations WHERE id = :id")
                .bind("id", id)
                .firstOrNull { row -> row.asBoolean("enabled") } ?: error("интеграция не найдена")
        }

    @Test
    fun `канал выключается и снова включается`() =
        runTest {
            val id = MessagingFixture.insertIntegration(orgId)

            setEnabled(orgId, id, enabled = false)
            assertEquals(false, enabled(id))

            setEnabled(orgId, id, enabled = true)
            assertEquals(true, enabled(id))
        }

    @Test
    fun `канал другой организации не найден и не меняется`() =
        runTest {
            val id = MessagingFixture.insertIntegration(otherOrgId)

            val result = assertFailsWith<AppError> { setEnabled(orgId, id, enabled = false) }

            assertEquals("CHANNEL_NOT_FOUND", result.code)
            assertEquals(true, enabled(id))
        }
}
