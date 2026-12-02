package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class AssistantMessage(
    @SerialName("id")
    val id: Uuid,
    @SerialName("role")
    val role: AssistantMessageRole,
    @SerialName("text")
    val text: String,
    @SerialName("status")
    val status: AssistantMessageStatus,
    @SerialName("blocks")
    val blocks: List<AssistantBlock> = emptyList(),
    @SerialName("errorCode")
    val errorCode: String? = null,
    @SerialName("attachments")
    val attachments: List<String> = emptyList(),
)
