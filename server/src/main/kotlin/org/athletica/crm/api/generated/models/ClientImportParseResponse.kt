package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientImportParseResponse(
    @SerialName("originalName")
    val originalName: String,
    @SerialName("totalRows")
    val totalRows: Int,
    @SerialName("columns")
    val columns: List<String>,
    @SerialName("sampleRows")
    val sampleRows: List<List<String?>>,
    @SerialName("uniqueValuesPerColumn")
    val uniqueValuesPerColumn: Map<String, List<String>>,
)
