package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
@SerialName("import_completed")
data class AssistantBlockImportCompleted(
    @SerialName("draftId")
    val draftId: Uuid,
    @SerialName("created")
    val created: Int,
) : AssistantBlock
