package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class CashAccountBalancesResponse(
    @SerialName("accounts")
    val accounts: List<CashAccountSchema>,
    @SerialName("total")
    val total: Money,
)
