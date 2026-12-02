package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class InitiatePaymentRequest(
    @SerialName("amount")
    val amount: Long,
    @SerialName("description")
    val description: String,
)
