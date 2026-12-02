package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ColumnMapping(
    @SerialName("sourceColumn")
    val sourceColumn: String,
    @SerialName("target")
    val target: ImportTarget,
)
