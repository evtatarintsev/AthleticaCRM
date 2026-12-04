package org.athletica.crm

import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.cashaccounts.CashAccounts
import org.athletica.crm.domain.ledger.Ledger
import org.athletica.crm.domain.ledger.LedgerEntries
import org.athletica.crm.domain.ledger.LedgerOwner
import org.athletica.crm.domain.org.DbOrgCalendar
import org.athletica.crm.domain.org.OrgCalendar
import org.athletica.crm.domain.sales.Sales
import org.athletica.crm.usecases.finance.ClientPayments
import kotlin.time.Clock

/** Задаёт аванс для теста проекции через настоящую сбалансированную запись. */
suspend fun setClientAdvance(orgId: OrgId, clientId: ClientId, amount: Money) {
    run {
        TestPostgres.db.transaction {
            context(SystemRequestContext(orgId = orgId, currency = amount.currency)) {
                val ledger = testLedger()
                val account = ledger.account(LedgerOwner.Advance(clientId))
                val delta = amount + ledger.balance(account)
                if (!delta.isZero) ledger.record(LedgerEntries.adjustment(account, ledger.account(LedgerOwner.Adjustment), delta), DbOrgCalendar(Clock.System).today())
            }
        }
    }
}

/** Календарь организации на системных часах — для тестов, которым не нужно управлять временем. */
fun systemCalendar(): OrgCalendar = DbOrgCalendar(Clock.System)

/** Главная книга на системных часах. */
fun testLedger(): Ledger = Ledger(systemCalendar(), Clock.System)

/** Продажи на системных часах. */
fun testSales(): Sales = Sales(testLedger(), systemCalendar())

/** Кассы и счета на системных часах. */
fun testCashAccounts(): CashAccounts = CashAccounts(testLedger(), systemCalendar())

/** Платежи клиентов на системных часах с журналом аудита [audit]. */
fun testClientPayments(audit: AuditLog = PostgresAuditLog()): ClientPayments = ClientPayments(testLedger(), testCashAccounts(), sales = testSales(), calendar = systemCalendar(), audit = audit)
