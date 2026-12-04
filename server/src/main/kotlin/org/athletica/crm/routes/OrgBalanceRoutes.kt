package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.OrgBalanceApi
import org.athletica.crm.api.generated.models.OrgBalanceDetailResponse
import org.athletica.crm.api.generated.models.OrgBalanceJournalEntry
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.permissions.requireOrgBalanceAccess
import org.athletica.crm.domain.audit.AuditLog
import org.athletica.crm.domain.orgbalance.OrgBalanceEntry
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.storage.Database

/** Реализация [OrgBalanceApi]: текущий баланс организации и история операций. */
context(db: Database, audit: AuditLog)
fun orgBalanceApi(orgBalances: OrgBalances): OrgBalanceApi =
    object : OrgBalanceApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun detail(call: RoutingCall): OrgBalanceDetailResponse =
            db.transaction {
                requireOrgBalanceAccess()
                val balance = orgBalances.current()
                OrgBalanceDetailResponse(
                    totalAmount = balance.totalAmount,
                    history = balance.history.map { it.toJournalEntry() },
                )
            }
    }

/** Запись журнала баланса организации для ответа. */
private fun OrgBalanceEntry.toJournalEntry() =
    OrgBalanceJournalEntry(
        id = id,
        amount = amount,
        balanceAfter = balanceAfter,
        operationType = operationType,
        description = description,
        createdAt = createdAt,
    )
