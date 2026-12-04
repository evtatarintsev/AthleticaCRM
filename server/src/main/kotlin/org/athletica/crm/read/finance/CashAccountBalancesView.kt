package org.athletica.crm.read.finance

import org.athletica.crm.api.generated.models.CashAccountBalancesResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.storage.Transaction

/** Остатки всех доступных сотруднику касс, включая архивные. */
interface CashAccountBalancesView {
    /** Кассы организации из [ctx], доступные сотруднику, с остатками и общим итогом. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun all(): CashAccountBalancesResponse
}
