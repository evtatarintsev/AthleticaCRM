package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AttendanceLabelListRequest(
    @SerialName("includeArchived")
    val includeArchived: Boolean = false,
)
