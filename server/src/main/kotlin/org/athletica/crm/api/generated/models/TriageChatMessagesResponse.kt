package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class TriageChatMessagesResponse(
    @SerialName("messages")
    val messages: List<TriageMessageSchema>,
)
