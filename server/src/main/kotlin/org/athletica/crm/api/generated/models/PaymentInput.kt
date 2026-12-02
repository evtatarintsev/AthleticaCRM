package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class PaymentInput(
    @SerialName("cash")
    val cash: List<CashPaymentInput> = emptyList(),
    @SerialName("fromAdvance")
    val fromAdvance: Money? = null,
)
