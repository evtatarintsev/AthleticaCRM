package org.athletica.crm.domain.channels

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import org.athletica.crm.MessagingFixture
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asString
import org.athletica.infra.messaging.ProviderChannelTransports
import org.athletica.infra.messaging.smsaero.smsAeroTestApi
import org.athletica.infra.messaging.telegram.telegramTestApi
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.Clock

/**
 * Тесты журнала изменений интеграций [AuditChannelIntegrations]: в журнал пишутся имя и вид канала без секретов,
 * имя — строкой JSON, а не интерполяцией (кавычка в имени не ломает и не дописывает запись). Ту же запись пишет
 * Rust-сервер (`domain::channels`).
 */
class AuditChannelIntegrationsTest {
    private val orgId = OrgId.new()
    private val ctx = employeeContext(orgId = orgId)
    private val integrations =
        AuditChannelIntegrations(
            DbChannelIntegrations(
                ProviderChannelTransports(telegramTestApi { error("Bot API не вызывается") }, smsAeroTestApi { error("SMS Aero не вызывается") }),
                DbClientContacts(Clock.System),
                DbChannelBindings(),
            ),
            PostgresAuditLog(),
        )

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            MessagingFixture.insertOrg(orgId)
            TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, 'audit@example.com', 'h')")
                .bind("id", ctx.userId).execute()
        }
    }

    @Test
    fun `имя с кавычками пишется в журнал строкой JSON без секретов`() =
        runTest {
            val id = ChannelIntegrationId.new()
            val name = NonBlankName.from("""Бот "Динамо", "kind":"x""")
            TestPostgres.db.transaction {
                context(ctx) {
                    integrations.add(id, name, ChannelConfig.TelegramBot(botToken = "1:secret-token"))
                    integrations.update(id, name, ChannelConfig.TelegramBot(botToken = "2:secret-token"))
                }
            }

            val data =
                TestPostgres.db.sql("SELECT data::text AS data FROM audit_logs WHERE entity_id = :id ORDER BY id")
                    .bind("id", id)
                    .list { it.asString("data") }

            assertEquals(
                listOf(
                    """{"name":"Бот \"Динамо\", \"kind\":\"x","kind":"TelegramBot","enabled":true}""",
                    """{"name":"Бот \"Динамо\", \"kind\":\"x","kind":"TelegramBot"}""",
                ).map { Json.parseToJsonElement(it) },
                data.map { Json.parseToJsonElement(it) },
            )
        }
}
