package org.athletica.crm.domain.channels

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.MessagingFixture
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.employeeContext
import org.athletica.crm.testName
import org.athletica.infra.messaging.ProviderChannelTransports
import org.athletica.infra.messaging.smsaero.smsAeroTestApi
import org.athletica.infra.messaging.telegram.telegramTestApi
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.time.Clock

/** Тесты правила «один бот — одна интеграция» в [DbChannelIntegrations]. */
class TelegramBotUniquenessTest {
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

    private suspend fun add(org: OrgId, id: ChannelIntegrationId, token: String): Unit =
        run {
            TestPostgres.db.transaction {
                context(employeeContext(orgId = org)) {
                    integrations.add(id, testName("Бот"), ChannelConfig.TelegramBot(botToken = token, botUsername = "club_bot"))
                }
            }
        }

    @Test
    fun `вторая интеграция с тем же токеном в другой организации отклоняется`() =
        runTest {
            add(orgId, ChannelIntegrationId.new(), "123:abc")

            val result = assertFailsWith<AppError> { add(otherOrgId, ChannelIntegrationId.new(), "123:abc") }

            assertEquals("TELEGRAM_BOT_IN_USE", result.code)
        }

    @Test
    fun `сохранение интеграции с её же токеном проходит`() =
        runTest {
            val id = ChannelIntegrationId.new()
            add(orgId, id, "123:abc")

            val result =
                run {
                    TestPostgres.db.transaction {
                        context(employeeContext(orgId = orgId)) {
                            integrations.update(id, testName("Бот клуба"), ChannelConfig.TelegramBot(botToken = "123:abc"))
                        }
                    }
                }
        }
}
