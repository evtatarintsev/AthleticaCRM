package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppLoginRequest(
    @SerialName("phone")
    val phone: String,
    @SerialName("code")
    val code: String? = null,
    @SerialName("acceptedTermsVersion")
    val acceptedTermsVersion: String? = null,
)
