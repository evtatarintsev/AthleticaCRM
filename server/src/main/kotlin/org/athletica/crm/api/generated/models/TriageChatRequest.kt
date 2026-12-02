package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class TriageChatRequest(
    @SerialName("integrationId")
    val integrationId: ChannelIntegrationId,
    @SerialName("address")
    val address: String,
)
