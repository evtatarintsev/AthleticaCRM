package org.athletica.crm.read.finance

import org.athletica.crm.api.generated.models.CashArticlesResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.storage.Transaction

/** Справочник статей ДДС для форм и фильтров. */
interface CashArticlesView {
    /** Все статьи организации из [ctx], включая архивные и системные. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun all(): CashArticlesResponse
}
