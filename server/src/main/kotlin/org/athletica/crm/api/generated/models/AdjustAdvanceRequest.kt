package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.money.Money

@Serializable
data class AdjustAdvanceRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("amount")
    val amount: Money,
    @SerialName("comment")
    val comment: String,
)
