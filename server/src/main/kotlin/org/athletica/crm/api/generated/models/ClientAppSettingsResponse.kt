package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppSettingsResponse(
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("loginSuspended")
    val loginSuspended: Boolean,
)
