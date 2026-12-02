package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class ChannelIntegrationSchema(
    @SerialName("id")
    val id: ChannelIntegrationId,
    @SerialName("name")
    val name: String,
    @SerialName("settings")
    val settings: ChannelSettingsSchema,
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("share")
    val share: ChannelShareSchema?,
)
