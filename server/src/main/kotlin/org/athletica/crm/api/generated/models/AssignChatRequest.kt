package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class AssignChatRequest(
    @SerialName("integrationId")
    val integrationId: ChannelIntegrationId,
    @SerialName("address")
    val address: String,
    @SerialName("clientId")
    val clientId: ClientId,
)
