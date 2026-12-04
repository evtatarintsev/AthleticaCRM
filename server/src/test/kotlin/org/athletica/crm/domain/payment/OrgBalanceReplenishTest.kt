package org.athletica.crm.domain.payment

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.athletica.crm.storage.asString
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.uuid.Uuid

/** Интеграционные тесты метода [org.athletica.crm.domain.orgbalance.OrgBalance.replenish]. */
class OrgBalanceReplenishTest {
    private val orgBalances = DbOrgBalances()

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    @Test
    fun `replenish зачисляет сумму на баланс с типом replenishment`() =
        run {
            runTest {
                val orgId = insertOrg()
                val ctx = SystemRequestContext(orgId = OrgId(orgId), currency = Currency.RUB)

                val result =
                    run {
                        TestPostgres.db.transaction {
                            context(ctx) {
                                val balance = orgBalances.current()
                                balance.replenish(
                                    amount = Money(50_000, Currency.RUB),
                                    description = "Пополнение баланса, платёж #ext_001",
                                )
                            }
                        }
                    }

                // Проверяем запись в журнале
                val operationType =
                    TestPostgres.db
                        .sql("SELECT operation_type FROM org_balance_journal WHERE org_id = :orgId")
                        .bind("orgId", orgId)
                        .firstOrNull { row -> row.asString("operation_type") }

                assertEquals("replenishment", operationType)
            }
        }

    @Test
    fun `replenish обновляет баланс организации`() =
        run {
            runTest {
                val orgId = insertOrg()
                val ctx = SystemRequestContext(orgId = OrgId(orgId), currency = Currency.RUB)

                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val balance = orgBalances.current()
                            balance.replenish(Money(10_000, Currency.RUB), "Первое пополнение")
                        }
                    }
                }
                run {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val balance = orgBalances.current()
                            balance.replenish(Money(20_000, Currency.RUB), "Второе пополнение")
                        }
                    }
                }

                val totalAmount =
                    TestPostgres.db
                        .sql("SELECT COALESCE(SUM(amount), 0) AS total FROM org_balance_journal WHERE org_id = :orgId")
                        .bind("orgId", orgId)
                        .firstOrNull { row -> row.get("total", java.math.BigDecimal::class.java)!! }

                assertEquals(java.math.BigDecimal("300.00"), totalAmount)
            }
        }

    @Test
    fun `replenish с нулевой суммой возвращает ошибку`() =
        runTest {
            val orgId = insertOrg()
            val ctx = SystemRequestContext(orgId = OrgId(orgId), currency = Currency.RUB)

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val balance = orgBalances.current()
                            balance.replenish(Money(0, Currency.RUB), "Нулевое пополнение")
                        }
                    }
                }

            result
        }

    @Test
    fun `replenish с отрицательной суммой возвращает ошибку`() =
        runTest {
            val orgId = insertOrg()
            val ctx = SystemRequestContext(orgId = OrgId(orgId), currency = Currency.RUB)

            val result =
                assertFailsWith<AppError> {
                    TestPostgres.db.transaction {
                        context(ctx) {
                            val balance = orgBalances.current()
                            balance.replenish(Money(-10_000, Currency.RUB), "Отрицательное пополнение")
                        }
                    }
                }

            result
        }

    // ── Хелперы ──────────────────────────────────────────────────────────────

    private suspend fun insertOrg(name: String = "Тестовая организация"): Uuid =
        run {
            val orgId = Uuid.generateV7()
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId)
                .bind("name", name)
                .execute()
            return orgId
        }
}
