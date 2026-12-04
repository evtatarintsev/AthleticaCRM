package org.athletica.crm.usecases.clientapp

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.ClientAppInvitePreviewResponse
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.clientapp.ClientAppAccessStatus
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.channels.ChannelTransport
import org.athletica.crm.domain.channels.ChannelTransports
import org.athletica.crm.domain.channels.DbChannelBindings
import org.athletica.crm.domain.channels.DbChannelIntegrations
import org.athletica.crm.domain.channels.SendResult
import org.athletica.crm.domain.clientapp.AuditClientAppSettings
import org.athletica.crm.domain.clientapp.ClientAppConfig
import org.athletica.crm.domain.clientapp.DbClientAppAccesses
import org.athletica.crm.domain.clientapp.DbClientAppSettings
import org.athletica.crm.domain.clientcontacts.DbClientContacts
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.conversations.DbConversations
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.domain.messagedelivery.DbDeliveries
import org.athletica.crm.domain.org.DbOrganizations
import org.athletica.crm.employeeContext
import org.athletica.crm.read.clientappadmin.DbClientAppInvitePreviewView
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Duration.Companion.days
import kotlin.uuid.Uuid

/** Тесты управления кабинетом из CRM ([ClientAppAdmin]) и подготовки массового приглашения. */
class ClientAppAdminTest {
    private val mom = "+7 903 123-45-67"
    private val dad = "+7 903 765-43-21"
    private val accesses = DbClientAppAccesses(Clock.System)
    private val admin =
        ClientAppAdmin(
            AuditClientAppSettings(DbClientAppSettings(), PostgresAuditLog()),
            accesses,
            ClientAppFixture.billing(),
            DbChannelIntegrations(
                object : ChannelTransports {
                    override fun transport(config: ChannelConfig): ChannelTransport =
                        object : ChannelTransport {
                            override suspend fun send(address: String, body: String): SendResult = SendResult.Sent("ref")
                        }
                },
                DbClientContacts(Clock.System),
                DbChannelBindings(),
            ),
            DbConversations(Clock.System),
            DbDeliveries(Clock.System),
            DbOrganizations(),
            ClientAppConfig("https://clients.example.com", "v1", secureCookies = true),
            PostgresAuditLog(),
        )

    private val userId = UserId.new()

    @Before
    fun setUp() {
        TestPostgres.truncate()
        run {
            runBlocking {
                TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, 'admin@example.com', 'h')").bind("id", userId).execute()
            }
        }
    }

    /** Контекст сотрудника организации [orgId] с валютой [currency]; [manager] — с правом `CAN_MANAGE_CLIENT_APP`. */
    private fun employee(
        orgId: OrgId,
        manager: Boolean = true,
        currency: Currency = Currency.RUB,
    ): EmployeeRequestContext =
        employeeContext(
            orgId = orgId,
            userId = userId,
            currency = currency,
            permissions = EmployeePermission(emptyList(), if (manager) setOf(UserPermission.CAN_MANAGE_CLIENT_APP) else emptySet(), emptySet()),
        )

    /** Выполняет [block] в транзакции от имени сотрудника [ctx]. */
    private suspend fun <T> run(
        ctx: EmployeeRequestContext,
        block: suspend context(EmployeeRequestContext, Transaction) () -> T,
    ): T = TestPostgres.db.transaction { context(ctx) { block() } }

    /** Статусы доступов клиента [clientId] по номерам. */
    private suspend fun statuses(clientId: ClientId): Map<String, String> =
        run {
            TestPostgres.db.sql("SELECT phone_digits, status FROM client_app_access WHERE client_id = :id").bind("id", clientId)
                .list { it.asString("phone_digits") to it.asString("status") }.toMap()
        }

    /** Число доставок организации [orgId]. */
    private suspend fun deliveries(orgId: OrgId): Int = checkNotNull(TestPostgres.db.sql("SELECT count(*)::int AS n FROM message_deliveries WHERE org_id = :id").bind("id", orgId).firstOrNull { it.asInt("n") })

    /** Текст уведомлений организации [orgId]. */
    private suspend fun bodies(orgId: OrgId): List<String> = TestPostgres.db.sql("SELECT body FROM messages WHERE org_id = :id").bind("id", orgId).list { it.asString("body") }

    /** Добавляет клиенту [clientId] организации [orgId] телефон [phone] в позиции [position]. */
    private suspend fun addPhone(
        orgId: OrgId,
        clientId: ClientId,
        phone: String,
        position: Int = 1,
    ) = run {
        TestPostgres.db.sql("INSERT INTO client_contacts (id, org_id, client_id, type, value, position, is_primary) VALUES (:cid, :orgId, :id, 'PHONE', :phone, :pos, false)")
            .bind("cid", Uuid.generateV7()).bind("orgId", orgId).bind("id", clientId).bind("phone", phone).bind("pos", position).execute()
    }

    /** Клиент организации [orgId] без контактов. */
    private suspend fun clientWithoutPhone(orgId: OrgId): ClientId =
        run {
            val id = ClientId.new()
            TestPostgres.db.sql("INSERT INTO clients (id, org_id, name, gender) VALUES (:id, :orgId, 'Без телефона', 'MALE'::gender)")
                .bind("id", id).bind("orgId", orgId).execute()
            id
        }

    @Test
    fun `включение без права — PERMISSION_DENIED`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", cabinet = false, sms = true)

            val result = assertFailsWith<AppError> { run(employee(org, manager = false)) { admin.setEnabled(true) } }

            assertEquals("PERMISSION_DENIED", result.code)
        }

    @Test
    fun `долг до порога — CLIENT_APP_BALANCE_BELOW_THRESHOLD, в настройках предупреждение`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", cabinet = false).also { ClientAppFixture.balance(it, "-500.00") }

            val result = assertFailsWith<AppError> { run(employee(org)) { admin.setEnabled(true) } }

            assertEquals("CLIENT_APP_BALANCE_BELOW_THRESHOLD", result.code)
            assertTrue(run(employee(org)) { admin.loginSuspended() })
        }

    @Test
    fun `организация не в рублях — CLIENT_APP_CURRENCY_UNSUPPORTED`() =
        runTest {
            val org = ClientAppFixture.org("Тенге", cabinet = false, currency = Currency.KZT)

            val result = assertFailsWith<AppError> { run(employee(org, currency = Currency.KZT)) { admin.setEnabled(true) } }

            assertEquals("CLIENT_APP_CURRENCY_UNSUPPORTED", result.code)
        }

    @Test
    fun `долг накопился при включённом кабинете — кабинет включён, в настройках предупреждение`() =
        runTest {
            val org = ClientAppFixture.org("Динамо").also { ClientAppFixture.balance(it, "-700.00") }

            assertTrue(run(employee(org)) { DbClientAppSettings().enabled() })
            assertTrue(run(employee(org)) { admin.loginSuspended() })
        }

    @Test
    fun `нет интеграций, баланс 0 — кабинет включается, изменение в аудите`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", cabinet = false)

            run(employee(org)) { admin.setEnabled(true) }.also { it }

            assertTrue(run(employee(org)) { DbClientAppSettings().enabled() })
            val audited = TestPostgres.db.sql("SELECT count(*)::int AS n FROM audit_logs WHERE org_id = :id AND entity_type = 'client_app_settings'").bind("id", org).firstOrNull { it.asInt("n") }
            assertEquals(1, audited)
        }

    @Test
    fun `пригласить клиента с двумя телефонами — оба приглашены, уведомление на оба без данных клиента`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)
            val ivan = ClientAppFixture.client(org, mom, status = null, name = "Иван Петров")
            addPhone(org, ivan, dad)

            val notified = run(employee(org, manager = false)) { admin.invite(ivan) }

            assertTrue(notified)
            assertEquals(mapOf("79031234567" to "INVITED", "79037654321" to "INVITED"), statuses(ivan))
            assertEquals(2, deliveries(org))
            val body = bodies(org).single()
            assertTrue("Динамо" in body && "https://clients.example.com" in body)
            assertFalse("Иван" in body)
        }

    @Test
    fun `нет канала — приглашение действует, уведомление не ушло`() =
        runTest {
            val org = ClientAppFixture.org("Динамо")
            val ivan = ClientAppFixture.client(org, mom, status = null)

            val notified = run(employee(org)) { admin.invite(ivan) }

            assertFalse(notified)
            assertEquals(mapOf("79031234567" to "INVITED"), statuses(ivan))
            assertEquals(0, deliveries(org))
        }

    @Test
    fun `кабинет выключен — CLIENT_APP_DISABLED`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", cabinet = false, sms = true)
            val ivan = ClientAppFixture.client(org, mom, status = null)

            val result = assertFailsWith<AppError> { run(employee(org)) { admin.invite(ivan) } }

            assertEquals("CLIENT_APP_DISABLED", result.code)
        }

    @Test
    fun `из карточки приглашаются и номера «это не я» и «отключён»`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)
            val ivan = ClientAppFixture.client(org, mom, status = ClientAppAccessStatus.NOT_ME)
            val maria = ClientAppFixture.client(org, dad, status = ClientAppAccessStatus.DISABLED)

            run(employee(org)) { admin.invite(ivan) }
            run(employee(org)) { admin.invite(maria) }

            assertEquals("INVITED", statuses(ivan).values.single())
            assertEquals("INVITED", statuses(maria).values.single())
        }

    @Test
    fun `массовое приглашение — подсчёт, повторный запуск, «это не я» и «отключён» не затронуты`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)
            val ready = listOf(ClientAppFixture.client(org, mom, status = null), ClientAppFixture.client(org, dad, status = null))
            val notMe = ClientAppFixture.client(org, "+7 900 000-00-01", status = ClientAppAccessStatus.NOT_ME)
            val disabled = ClientAppFixture.client(org, "+7 900 000-00-02", status = ClientAppAccessStatus.DISABLED)
            clientWithoutPhone(org)
            val ctx = employee(org)
            val preview = DbClientAppInvitePreviewView()

            val before = run(ctx) { preview.preview(null) }
            val first = run(ctx) { admin.bulkInvite(null) }
            val second = run(ctx) { admin.bulkInvite(null) }
            val after = run(ctx) { preview.preview(null) }

            assertEquals(ClientAppInvitePreviewResponse(ready = 2, withoutPhone = 1), before)
            assertEquals(BulkInvite(2, true), first)
            assertEquals(BulkInvite(0, true), second)
            assertEquals(ClientAppInvitePreviewResponse(ready = 0, withoutPhone = 1), after)
            ready.forEach { assertEquals("INVITED", statuses(it).values.single()) }
            assertEquals("NOT_ME", statuses(notMe).values.single())
            assertEquals("DISABLED", statuses(disabled).values.single())
            assertEquals(2, deliveries(org))
        }

    @Test
    fun `массовое приглашение без права — PERMISSION_DENIED`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)

            val result = assertFailsWith<AppError> { run(employee(org, manager = false)) { admin.bulkInvite(null) } }

            assertEquals("PERMISSION_DENIED", result.code)
        }

    @Test
    fun `напомнить второй раз за сутки нельзя, через сутки — можно`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)
            val yesterday = ClientAppFixture.client(org, mom, invitedAt = Clock.System.now() - 2.days)
            val phone = checkNotNull(PhoneDigits.from(mom))

            val first = run(employee(org)) { admin.remind(yesterday, phone) }
            val second = assertFailsWith<AppError> { run(employee(org)) { admin.remind(yesterday, phone) } }

            assertTrue(first)
            assertEquals("CLIENT_APP_REMIND_TOO_SOON", second.code)
            assertEquals(1, deliveries(org))
            val audited = TestPostgres.db.sql("SELECT count(*)::int AS n FROM audit_logs WHERE org_id = :id AND entity_type = 'client_app_access'").bind("id", org).firstOrNull { it.asInt("n") }
            assertEquals(1, audited)
        }

    @Test
    fun `отключение в одной организации не трогает профили другой и сеансы аккаунта`() =
        runTest {
            val dynamo = ClientAppFixture.org("Динамо", sms = true)
            val volna = ClientAppFixture.org("Волна", sms = true)
            val dynamoIvan = ClientAppFixture.client(dynamo, mom, ClientAppAccessStatus.CONNECTED)
            val volnaIvan = ClientAppFixture.client(volna, mom, ClientAppAccessStatus.CONNECTED)
            val account = ClientAppFixture.account(mom)
            run {
                TestPostgres.db.sql(
                    """
                    INSERT INTO client_app_sessions (id, account_id, platform, created_at, last_seen_at, refresh_jti, rotated_at)
                    VALUES (:id, :account, 'WEB', now(), now(), :jti, now())
                    """.trimIndent(),
                ).bind("id", Uuid.generateV7()).bind("account", account).bind("jti", Uuid.generateV7()).execute()
            }

            run(employee(dynamo, manager = false)) { admin.disable(dynamoIvan, checkNotNull(PhoneDigits.from(mom))) }

            assertEquals("DISABLED", statuses(dynamoIvan).values.single())
            assertEquals("CONNECTED", statuses(volnaIvan).values.single())
            val sessions = TestPostgres.db.sql("SELECT count(*)::int AS n FROM client_app_sessions WHERE account_id = :id").bind("id", account).firstOrNull { it.asInt("n") }
            assertEquals(1, sessions)
        }

    @Test
    fun `отключить номер «это не я» нельзя`() =
        runTest {
            val org = ClientAppFixture.org("Динамо", sms = true)
            val ivan = ClientAppFixture.client(org, mom, ClientAppAccessStatus.NOT_ME)

            val result = assertFailsWith<AppError> { run(employee(org)) { admin.disable(ivan, checkNotNull(PhoneDigits.from(mom))) } }

            assertEquals("CLIENT_APP_ACCESS_CHANGED", result.code)
        }
}
