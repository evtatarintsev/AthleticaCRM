package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AssistantStatusResponse(
    @SerialName("available")
    val available: Boolean,
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("permitted")
    val permitted: Boolean,
)
