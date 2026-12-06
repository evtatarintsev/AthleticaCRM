package org.athletica.crm.domain.org

import kotlinx.coroutines.runBlocking
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Организация и её баланс читаются из БД на каждый запрос (D18 `rust-server-migration`):
 * изменение, сделанное мимо Kotlin-сервера (прямым SQL или Rust-сервером), видно следующему чтению.
 */
class OrgFreshReadTest {
    private val organizations = DbOrganizations()
    private val balances = DbOrgBalances()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Контекст запроса к организации [orgId]. */
    private fun ctx(orgId: OrgId) = SystemRequestContext(orgId = orgId, currency = Currency.RUB)

    /** Пояс организации [orgId], прочитанный отдельной транзакцией, как в новом запросе. */
    private suspend fun timezone(orgId: OrgId): String = TestPostgres.db.transaction { context(ctx(orgId)) { organizations.current().timezone } }

    /** Баланс организации [orgId], прочитанный отдельной транзакцией, как в новом запросе. */
    private suspend fun balance(orgId: OrgId): Money = TestPostgres.db.transaction { context(ctx(orgId)) { balances.current().totalAmount } }

    @Test
    fun `пояс, изменённый прямым SQL, виден следующему запросу`() =
        runBlocking {
            val orgId = ClientAppFixture.org("Волна")
            val before = timezone(orgId)

            TestPostgres.db.sql("UPDATE organizations SET timezone = 'Asia/Vladivostok' WHERE id = :orgId").bind("orgId", orgId).execute()

            assertEquals("Asia/Vladivostok", timezone(orgId), "до изменения был $before")
        }

    @Test
    fun `баланс, изменённый прямым SQL, виден следующему запросу`() =
        runBlocking {
            val orgId = ClientAppFixture.org("Волна")
            assertEquals(Money(0, Currency.RUB), balance(orgId))

            ClientAppFixture.balance(orgId, "10.00")

            assertEquals(Money(1_000, Currency.RUB), balance(orgId))
        }
}
