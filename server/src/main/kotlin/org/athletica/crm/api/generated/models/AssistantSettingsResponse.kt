package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AssistantSettingsResponse(
    @SerialName("available")
    val available: Boolean,
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("dailyMessageLimit")
    val dailyMessageLimit: Int,
    @SerialName("acceptedMessages")
    val acceptedMessages: Int,
)
