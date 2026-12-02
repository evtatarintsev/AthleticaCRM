package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.money.Money

@Serializable
data class ReturnSaleRequest(
    @SerialName("saleId")
    val saleId: SaleId,
    @SerialName("amount")
    val amount: Money,
    @SerialName("reason")
    val reason: String,
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId? = null,
)
