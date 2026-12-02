package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class ClientAppBalanceResponse(
    @SerialName("balance")
    val balance: Money,
    @SerialName("unpaidSessions")
    val unpaidSessions: Int,
    @SerialName("entries")
    val entries: List<ClientAppBalanceEntrySchema>,
)
