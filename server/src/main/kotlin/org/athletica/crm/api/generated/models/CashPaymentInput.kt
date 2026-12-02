package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.money.Money

@Serializable
data class CashPaymentInput(
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId,
    @SerialName("amount")
    val amount: Money,
)
