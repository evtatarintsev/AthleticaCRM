package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
@SerialName("import_draft")
data class AssistantBlockImportDraft(
    @SerialName("draftId")
    val draftId: Uuid,
    @SerialName("status")
    val status: AssistantDraftStatus,
    @SerialName("counts")
    val counts: AssistantImportCounts,
    @SerialName("problems")
    val problems: List<AssistantImportRow>,
    @SerialName("preview")
    val preview: List<AssistantImportRow>,
    @SerialName("customFieldLabels")
    val customFieldLabels: Map<String, String> = emptyMap(),
) : AssistantBlock
