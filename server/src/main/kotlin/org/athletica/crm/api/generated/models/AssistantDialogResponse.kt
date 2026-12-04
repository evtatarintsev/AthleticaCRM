package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class AssistantDialogResponse(
    @SerialName("id")
    val id: Uuid,
    @SerialName("messages")
    val messages: List<AssistantMessage>,
)
