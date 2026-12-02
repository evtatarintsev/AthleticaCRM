package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class YookassaWebhook(
    @SerialName("type")
    val type: String,
    @SerialName("event")
    val event: String,
    @SerialName("object")
    val `object`: YookassaWebhookPayment,
)
