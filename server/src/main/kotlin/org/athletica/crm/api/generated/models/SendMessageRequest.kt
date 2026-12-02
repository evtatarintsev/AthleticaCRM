package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.ClientContactId
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class SendMessageRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("channelIntegrationId")
    val channelIntegrationId: ChannelIntegrationId,
    @SerialName("body")
    val body: String,
    @SerialName("contactId")
    val contactId: ClientContactId? = null,
)
