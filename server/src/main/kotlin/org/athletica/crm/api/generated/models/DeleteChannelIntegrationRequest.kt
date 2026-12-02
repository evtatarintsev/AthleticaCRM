package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class DeleteChannelIntegrationRequest(
    @SerialName("id")
    val id: ChannelIntegrationId,
)
