package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class LoginResponse(
    @SerialName("accessToken")
    val accessToken: String,
    @SerialName("refreshToken")
    val refreshToken: String,
)
