package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AssistantImportCounts(
    @SerialName("total")
    val total: Int,
    @SerialName("ready")
    val ready: Int,
    @SerialName("exists")
    val exists: Int,
    @SerialName("duplicateInFile")
    val duplicateInFile: Int,
    @SerialName("possibleDuplicate")
    val possibleDuplicate: Int,
    @SerialName("error")
    val error: Int,
    @SerialName("warnings")
    val warnings: Int,
)
