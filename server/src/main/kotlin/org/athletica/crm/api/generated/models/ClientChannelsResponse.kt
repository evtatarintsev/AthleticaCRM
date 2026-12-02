package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientChannelsResponse(
    @SerialName("channels")
    val channels: List<ClientChannelSchema>,
)
