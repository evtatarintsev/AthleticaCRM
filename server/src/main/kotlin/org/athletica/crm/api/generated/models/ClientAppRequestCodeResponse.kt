package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppRequestCodeResponse(
    @SerialName("sent")
    val sent: Boolean,
    @SerialName("retryAfterSeconds")
    val retryAfterSeconds: Long,
    @SerialName("termsVersion")
    val termsVersion: String,
)
