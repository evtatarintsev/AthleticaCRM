package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppRefreshRequest(
    @SerialName("refreshToken")
    val refreshToken: String,
)
