package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class DeliverySchema(
    @SerialName("channelIntegrationId")
    val channelIntegrationId: ChannelIntegrationId,
    @SerialName("state")
    val state: DeliveryStateSchema,
    @SerialName("errorMessage")
    val errorMessage: String?,
)
