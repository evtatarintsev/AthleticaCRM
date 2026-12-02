package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class AssistantImportConfirmRequest(
    @SerialName("draftId")
    val draftId: Uuid,
)
