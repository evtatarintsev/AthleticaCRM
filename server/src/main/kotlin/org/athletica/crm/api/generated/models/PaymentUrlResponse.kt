package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class PaymentUrlResponse(
    @SerialName("paymentId")
    val paymentId: Uuid,
    @SerialName("confirmationUrl")
    val confirmationUrl: String,
)
