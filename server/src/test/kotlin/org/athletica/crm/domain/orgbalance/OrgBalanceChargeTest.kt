package org.athletica.crm.domain.orgbalance

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.storage.asString
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals

/** Тесты списания за подтверждение входа [OrgBalance.charge] и очереди записей журнала одной организации. */
class OrgBalanceChargeTest {
    private val balances = DbOrgBalances()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    private fun rub(minor: Long) = Money(minor, Currency.RUB)

    /** Списывает [amount] с баланса [orgId] отдельной транзакцией; возвращает баланс после списания. */
    private suspend fun charge(orgId: OrgId, amount: Money): Money =
        orThrow {
            TestPostgres.db.transaction {
                context(SystemRequestContext(orgId = orgId, currency = Currency.RUB)) {
                    balances.current().charge(amount, "Код входа в кабинет, Telegram").totalAmount
                }
            }
        }

    /** Пары (тип операции, остаток после неё) журнала [orgId] в порядке остатка по убыванию. */
    private suspend fun journal(orgId: OrgId): List<Pair<String, String>> =
        orThrow {
            TestPostgres.db.sql("SELECT operation_type::text AS t, balance_after::text AS b FROM org_balance_journal WHERE org_id = :orgId ORDER BY balance_after DESC")
                .bind("orgId", orgId)
                .list { it.asString("t") to it.asString("b") }
        }

    @Test
    fun `списание уводит баланс в минус и пишет остаток`() =
        runBlocking {
            val orgId = orThrow { ClientAppFixture.org("Волна") }

            assertEquals(rub(-1_50), charge(orgId, rub(1_50)))
            assertEquals(listOf("login_verification" to "-1.50"), journal(orgId))
        }

    @Test
    fun `два параллельных списания — у обоих верный остаток`() =
        runBlocking {
            val orgId = orThrow { ClientAppFixture.org("Волна") }
            orThrow { ClientAppFixture.balance(orgId, "10.00") }

            withContext(Dispatchers.IO) { List(2) { async { charge(orgId, rub(1_50)) } }.awaitAll() }

            assertEquals(listOf("admin_credit" to "10.00", "login_verification" to "8.50", "login_verification" to "7.00"), journal(orgId))
        }
}
