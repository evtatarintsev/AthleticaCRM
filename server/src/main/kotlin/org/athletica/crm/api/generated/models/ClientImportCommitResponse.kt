package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientImportCommitResponse(
    @SerialName("totalRows")
    val totalRows: Int,
    @SerialName("imported")
    val imported: Int,
    @SerialName("skipped")
    val skipped: Int,
    @SerialName("rows")
    val rows: List<ClientImportCommitResponseRowResult>,
    @SerialName("createdLeadSources")
    val createdLeadSources: List<ClientImportCommitResponseCreatedLeadSource> = emptyList(),
)
