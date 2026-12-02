package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class YookassaWebhookPayment(
    @SerialName("id")
    val id: String,
    @SerialName("status")
    val status: String,
    @SerialName("amount")
    val amount: YookassaAmount,
)
