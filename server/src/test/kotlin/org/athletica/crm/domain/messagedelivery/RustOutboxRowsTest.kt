package org.athletica.crm.domain.messagedelivery

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.domain.channels.ChannelTransport
import org.athletica.crm.domain.channels.ChannelTransports
import org.athletica.crm.domain.channels.DbChannelBindings
import org.athletica.crm.domain.channels.DbChannelIntegrations
import org.athletica.crm.domain.channels.SendResult
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.domain.conversations.Author
import org.athletica.crm.domain.conversations.DbConversations
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asString
import org.junit.Before
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.uuid.Uuid

/**
 * Совместимость outbox сообщений, который пишет Rust-сервер (`server-rs`, `domain::messaging::send_message`), с
 * воркером доставки [MessageDispatcher]: строки `messages` и `message_deliveries` из эталона
 * `server-rs/crates/domain/testdata/messaging/outbound.json` (его же сверяет тест Rust) доставляются, а запись
 * Kotlin совпадает с эталоном.
 */
class RustOutboxRowsTest {
    /** Эталон; тесты запускаются из каталога `server/`. */
    private val golden: JsonObject =
        Json.parseToJsonElement(File("../server-rs/crates/domain/testdata/messaging/outbound.json").readText()).jsonObject

    /** Идентификатор эталона с последней цифрой [n]. */
    private fun id(n: Int): Uuid = Uuid.parse("0190a1b2-c3d4-7e5f-8a9b-00000000000$n")

    private val orgId = OrgId(id(1))
    private val employeeId = EmployeeId(id(4))
    private val integrationId = ChannelIntegrationId(id(5))
    private val clientId = ClientId.new()

    /** Отправленные транспортом-заглушкой пары «адрес — текст»; диспетчер забирает и доставки параллельных тестов. */
    private val sent = mutableListOf<Pair<String, String>>()

    private val channels =
        DbChannelIntegrations(
            object : ChannelTransports {
                override fun transport(config: ChannelConfig): ChannelTransport =
                    object : ChannelTransport {
                        override suspend fun send(address: String, body: String): SendResult {
                            sent += address to body
                            return SendResult.Sent("provider-1")
                        }
                    }
            },
            DbClientContacts(Clock.System),
            DbChannelBindings(),
        )

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db.sql("INSERT INTO organizations (id, name) VALUES (:id, 'Org')").bind("id", orgId).execute()
            TestPostgres.db.sql("INSERT INTO employees (id, org_id, name) VALUES (:id, :orgId, 'Админ')")
                .bind("id", employeeId).bind("orgId", orgId).execute()
            TestPostgres.db.sql("INSERT INTO clients (id, org_id, name, gender) VALUES (:id, :orgId, 'Клиент', 'MALE'::gender)")
                .bind("id", clientId).bind("orgId", orgId).execute()
            TestPostgres.db.sql(
                """
                INSERT INTO channel_integrations (id, org_id, name, config, enabled)
                VALUES (:id, :orgId, 'SMS', :config::jsonb, true)
                """.trimIndent(),
            ).bind("id", integrationId).bind("orgId", orgId)
                .bind("config", """{"type":"twilio_sms","accountSid":"sid","authToken":"tok","from":"+10000000000"}""").execute()
        }
    }

    /** Строка таблицы [table] из эталона. */
    private fun row(table: String): String = golden.getValue(table).toString()

    /** Строка `to_jsonb` единственной записи организации в таблице [table] без ключей [except]. */
    private suspend fun stored(
        table: String,
        vararg except: String,
    ): JsonObject {
        val json =
            TestPostgres.db.sql("SELECT to_jsonb(t)::text AS row FROM $table t WHERE org_id = :orgId")
                .bind("orgId", orgId)
                .firstOrNull { it.asString("row") }!!
        return JsonObject(Json.parseToJsonElement(json).jsonObject - except.toSet())
    }

    /** Строка эталона [table] без ключей [except]. */
    private fun expected(
        table: String,
        vararg except: String,
    ): JsonObject = JsonObject(golden.getValue(table).jsonObject - except.toSet())

    @Test
    fun `доставка из Rust уходит провайдеру и переходит в SENT`() =
        runTest {
            TestPostgres.db.sql("INSERT INTO conversations (id, org_id, client_id) VALUES (:id, :orgId, :clientId)")
                .bind("id", id(2)).bind("orgId", orgId).bind("clientId", clientId).execute()
            listOf("messages", "message_deliveries").forEach { table ->
                TestPostgres.db.sql("INSERT INTO $table SELECT * FROM jsonb_populate_record(NULL::$table, :row::jsonb)")
                    .bind("row", row(table)).execute()
            }

            MessageDispatcher(TestPostgres.db, DbDeliveries(Clock.System), channels).pollOnce()

            assertTrue(("+79990001122" to "Привет") in sent, "отправлено: $sent")
            val state =
                TestPostgres.db.sql("SELECT state FROM message_deliveries WHERE org_id = :orgId")
                    .bind("orgId", orgId)
                    .firstOrNull { it.asString("state") }
            assertEquals("SENT", state)
        }

    @Test
    fun `запись Kotlin совпадает с эталоном`() =
        runTest {
            val conversations = DbConversations(Clock.System)
            val deliveries = DbDeliveries(Clock.System)
            TestPostgres.db.transaction {
                context(employeeContext(orgId = orgId, employeeId = employeeId)) {
                    val conversation = conversations.forClient(clientId)
                    val message = conversation.appendOutbound(Author.Employee(employeeId), "Привет")
                    deliveries.create(message.id, integrationId) { "+79990001122" }
                }
            }

            assertEquals(
                expected("messages", "id", "conversation_id", "created_at"),
                stored("messages", "id", "conversation_id", "created_at"),
            )
            assertEquals(
                expected("message_deliveries", "id", "message_id", "created_at"),
                stored("message_deliveries", "id", "message_id", "created_at"),
            )
        }
}
