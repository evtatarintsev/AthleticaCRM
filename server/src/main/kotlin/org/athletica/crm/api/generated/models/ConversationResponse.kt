package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class ConversationResponse(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("messages")
    val messages: List<MessageSchema>,
)
