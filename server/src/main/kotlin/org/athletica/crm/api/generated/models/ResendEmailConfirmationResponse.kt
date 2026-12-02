package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ResendEmailConfirmationResponse(
    @SerialName("status")
    val status: ResendEmailStatus,
    @SerialName("retryAfterSeconds")
    val retryAfterSeconds: Int,
)
