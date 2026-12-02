package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId
import org.athletica.crm.core.entityids.MessageId

@Serializable
@SerialName("inbound")
data class MessageSchemaInbound(
    @SerialName("id")
    val id: MessageId,
    @SerialName("body")
    val body: String,
    @SerialName("createdAt")
    val createdAt: String,
    @SerialName("receivedVia")
    val receivedVia: ChannelIntegrationId,
) : MessageSchema
