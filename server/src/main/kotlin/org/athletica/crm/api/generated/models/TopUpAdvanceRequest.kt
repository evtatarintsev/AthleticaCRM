package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class TopUpAdvanceRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("payment")
    val payment: PaymentInput,
    @SerialName("comment")
    val comment: String? = null,
)
