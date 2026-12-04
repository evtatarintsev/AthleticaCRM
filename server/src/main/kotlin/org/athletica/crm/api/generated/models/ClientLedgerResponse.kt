package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class ClientLedgerResponse(
    @SerialName("balance")
    val balance: Money,
    @SerialName("advance")
    val advance: Money,
    @SerialName("debt")
    val debt: Money,
    @SerialName("entries")
    val entries: List<ClientLedgerEntry>,
    @SerialName("salesWithDebt")
    val salesWithDebt: List<ClientDebtSchema>,
)
