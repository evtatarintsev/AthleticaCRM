package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ChannelListResponse(
    @SerialName("channels")
    val channels: List<ChannelIntegrationSchema>,
)
