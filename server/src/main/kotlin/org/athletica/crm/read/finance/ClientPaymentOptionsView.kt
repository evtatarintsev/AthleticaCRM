package org.athletica.crm.read.finance

import org.athletica.crm.api.generated.models.ClientLedgerResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.storage.Transaction

/** Аванс и долги клиента для блока оплаты; история операций кассиру не отдаётся. */
interface ClientPaymentOptionsView {
    /** Баланс, аванс и продажи с долгом клиента [clientId] без истории операций. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun byClient(clientId: ClientId): ClientLedgerResponse
}
