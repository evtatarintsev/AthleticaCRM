package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class AssistantSendRequest(
    @SerialName("dialogId")
    val dialogId: Uuid,
    @SerialName("text")
    val text: String,
    @SerialName("attachments")
    val attachments: List<UploadId> = emptyList(),
)
