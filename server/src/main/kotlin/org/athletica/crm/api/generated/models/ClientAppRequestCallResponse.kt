package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppRequestCallResponse(
    @SerialName("started")
    val started: Boolean,
    @SerialName("retryAfterSeconds")
    val retryAfterSeconds: Long,
    @SerialName("callPhone")
    val callPhone: String?,
    @SerialName("callPhoneHtml")
    val callPhoneHtml: String?,
    @SerialName("expiresInSeconds")
    val expiresInSeconds: Long,
    @SerialName("termsVersion")
    val termsVersion: String,
)
