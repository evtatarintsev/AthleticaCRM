package org.athletica.crm.read.finance

import org.athletica.crm.api.generated.models.ClientLedgerResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.storage.Transaction

/** История и итог лицевого счёта клиента для сотрудника с правом просмотра баланса. */
interface ClientLedgerView {
    /** Баланс, аванс, долги и история операций клиента [clientId] от новых к старым. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun byClient(clientId: ClientId): ClientLedgerResponse
}
