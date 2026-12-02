package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.Gender
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class ClientImportCommitRequest(
    @SerialName("uploadId")
    val uploadId: UploadId,
    @SerialName("columnMapping")
    val columnMapping: List<ColumnMapping>,
    @SerialName("defaultGender")
    val defaultGender: Gender,
    @SerialName("genderMapping")
    val genderMapping: Map<String, Gender> = emptyMap(),
    @SerialName("leadSourceMapping")
    val leadSourceMapping: Map<String, LeadSourceAction> = emptyMap(),
    @SerialName("dateFormat")
    val dateFormat: String? = null,
    @SerialName("dryRun")
    val dryRun: Boolean,
)
