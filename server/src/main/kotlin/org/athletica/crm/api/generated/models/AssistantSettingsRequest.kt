package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AssistantSettingsRequest(
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("dailyMessageLimit")
    val dailyMessageLimit: Int,
)
