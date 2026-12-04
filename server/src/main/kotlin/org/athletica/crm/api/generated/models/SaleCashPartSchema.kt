package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.money.Money

@Serializable
data class SaleCashPartSchema(
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId,
    @SerialName("cashAccountName")
    val cashAccountName: String,
    @SerialName("amount")
    val amount: Money,
)
