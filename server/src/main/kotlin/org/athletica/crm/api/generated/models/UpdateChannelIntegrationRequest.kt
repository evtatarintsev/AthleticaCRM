package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class UpdateChannelIntegrationRequest(
    @SerialName("id")
    val id: ChannelIntegrationId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("config")
    val config: ChannelConfigChange,
)
