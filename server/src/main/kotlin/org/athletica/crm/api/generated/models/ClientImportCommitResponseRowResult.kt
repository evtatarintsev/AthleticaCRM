package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientImportCommitResponseRowResult(
    @SerialName("rowNumber")
    val rowNumber: Int,
    @SerialName("status")
    val status: ClientImportCommitResponseStatus,
    @SerialName("errors")
    val errors: List<String> = emptyList(),
)
