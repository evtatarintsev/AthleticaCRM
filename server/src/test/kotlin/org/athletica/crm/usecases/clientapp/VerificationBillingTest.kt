package org.athletica.crm.usecases.clientapp

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.clientapp.auth.CodeIssue
import org.athletica.crm.domain.clientapp.auth.DbClientAppCodes
import org.athletica.crm.domain.clientapp.codes.CodeChannel
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Clock
import kotlin.time.Duration.Companion.days
import kotlin.uuid.Uuid

/** DB-тесты оплаты подтверждений входа [VerificationBilling]: плательщик, цена, порог и уведомление владельцу. */
class VerificationBillingTest {
    private val phone = "+7 903 123-45-67"
    private val digits = checkNotNull(PhoneDigits.from(phone))
    private val now = Clock.System.now()
    private var codes = 0

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    private suspend fun payer(billing: VerificationBilling = ClientAppFixture.billing()): OrgId? = orThrow { TestPostgres.db.transaction { billing.payer(digits) } }

    /** Строка кода, за которую списывают; коды разных вызовов — на разные номера, чтобы не упереться в лимит. */
    private suspend fun codeId(): Uuid =
        orThrow {
            val number = checkNotNull(PhoneDigits.from("7900000${(++codes).toString().padStart(4, '0')}"))
            (TestPostgres.db.transaction { DbClientAppCodes().issue(number, now) } as CodeIssue.Issued).id
        }

    private suspend fun charge(
        billing: VerificationBilling,
        orgId: OrgId,
        channel: CodeChannel = CodeChannel.TELEGRAM,
        id: Uuid? = null,
    ) {
        val code = id ?: codeId()
        orThrow { TestPostgres.db.transaction { billing.charge(code, orgId, channel) } }
    }

    /** Пары (описание, остаток после) операций входа организации [orgId] по возрастанию остатка. */
    private suspend fun journal(orgId: OrgId): List<Pair<String, String>> =
        orThrow {
            TestPostgres.db.sql("SELECT description, balance_after::text AS b FROM org_balance_journal WHERE org_id = :orgId AND operation_type = 'login_verification' ORDER BY balance_after")
                .bind("orgId", orgId).list { it.asString("description") to it.asString("b") }
        }

    /** Число уведомлений «Клиенты не могут войти» у организации [orgId]. */
    private suspend fun suspendedNotices(orgId: OrgId): Int =
        orThrow {
            TestPostgres.db.sql("SELECT count(*)::int AS n FROM notifications WHERE org_id = :orgId AND content::jsonb ->> 'kind' = 'client_app_login_suspended'")
                .bind("orgId", orgId).firstOrNull { it.asInt("n") } ?: 0
        }

    @Test
    fun `две организации — платит пригласившая последней`() =
        runBlocking {
            val volna =
                orThrow {
                    ClientAppFixture.client(ClientAppFixture.org("Динамо"), phone, invitedAt = now - 1.days)
                    ClientAppFixture.org("Волна").also { ClientAppFixture.client(it, phone, invitedAt = now) }
                }

            assertEquals(volna, payer())
        }

    @Test
    fun `свежая организация в долгу — платит следующая`() =
        runBlocking {
            val dinamo =
                orThrow {
                    val dinamo = ClientAppFixture.org("Динамо").also { ClientAppFixture.client(it, phone, invitedAt = now - 1.days) }
                    val volna = ClientAppFixture.org("Волна").also { ClientAppFixture.client(it, phone, invitedAt = now) }
                    ClientAppFixture.balance(volna, "-500.00")
                    dinamo
                }

            assertEquals(dinamo, payer())
        }

    @Test
    fun `единственная организация в долгу до порога — плательщика нет, доступ есть`() =
        runBlocking {
            orThrow { ClientAppFixture.org("Волна").also { ClientAppFixture.client(it, phone) }.let { ClientAppFixture.balance(it, "-500.00") } }

            assertNull(payer())
            assertTrue(orThrow { TestPostgres.db.transaction { ClientAppFixture.billing().accessible(digits) } })
        }

    @Test
    fun `кабинет выключен или номер без приглашения — плательщика и доступа нет`() =
        runBlocking {
            orThrow {
                ClientAppFixture.client(ClientAppFixture.org("Выключен", cabinet = false), phone)
                ClientAppFixture.client(ClientAppFixture.org("Без приглашения"), phone, status = null)
            }

            assertNull(payer())
            assertFalse(orThrow { TestPostgres.db.transaction { ClientAppFixture.billing().accessible(digits) } })
        }

    @Test
    fun `организация не в рублях — плательщика нет`() =
        runBlocking {
            orThrow { ClientAppFixture.client(ClientAppFixture.org("Тенге", currency = Currency.KZT), phone) }

            assertNull(payer())
        }

    @Test
    fun `цена с наценкой — списано 1,50`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна") }

            charge(ClientAppFixture.billing(telegram = Money(1_50, Currency.RUB)), volna)

            assertEquals(listOf("Код входа в кабинет, Telegram" to "-1.50"), journal(volna))
        }

    @Test
    fun `бесплатный звонок — операции нет`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна") }

            charge(ClientAppFixture.billing(), volna, CodeChannel.CALL)

            assertEquals(emptyList(), journal(volna))
        }

    @Test
    fun `двойной вызов для одного кода — одно списание`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна") }
            val billing = ClientAppFixture.billing(call = Money(1_00, Currency.RUB))
            val id = codeId()

            charge(billing, volna, CodeChannel.CALL, id)
            charge(billing, volna, CodeChannel.CALL, id)

            assertEquals(listOf("Вход в кабинет, звонок" to "-1.00"), journal(volna))
        }

    @Test
    fun `параллельные коды — остатки по очереди`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна").also { ClientAppFixture.balance(it, "10.00") } }
            val billing = ClientAppFixture.billing(telegram = Money(1_50, Currency.RUB))
            val ids = List(2) { codeId() }

            withContext(Dispatchers.IO) { ids.map { async { charge(billing, volna, id = it) } }.awaitAll() }

            assertEquals(listOf("7.00", "8.50"), journal(volna).map { it.second })
        }

    @Test
    fun `порог пройден — владелец получает одно уведомление`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна").also { ClientAppFixture.owner(it) } }
            orThrow { ClientAppFixture.balance(volna, "-499.00") }
            val billing = ClientAppFixture.billing(telegram = Money(1_00, Currency.RUB))

            charge(billing, volna)
            assertEquals(1, suspendedNotices(volna))
            repeat(5) { charge(billing, volna) }

            assertEquals(1, suspendedNotices(volna))
        }

    @Test
    fun `порог пройден административным списанием — уведомления нет`() =
        runBlocking {
            val volna = orThrow { ClientAppFixture.org("Волна").also { ClientAppFixture.owner(it) } }
            orThrow { ClientAppFixture.balance(volna, "-600.00") }

            charge(ClientAppFixture.billing(telegram = Money(1_00, Currency.RUB)), volna)

            assertEquals(0, suspendedNotices(volna))
            assertFalse(orThrow { TestPostgres.db.transaction { ClientAppFixture.billing().solvent(volna) } })
        }

    @Test
    fun `сервер не стартует с порогом 0`() {
        assertFailsWith<IllegalArgumentException> { VerificationPrices(Money.zero(Currency.RUB), Money.zero(Currency.RUB), Money.zero(Currency.RUB)) }
    }
}
