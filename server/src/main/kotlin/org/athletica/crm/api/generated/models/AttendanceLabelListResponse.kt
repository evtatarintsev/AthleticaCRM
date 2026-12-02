package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AttendanceLabelListResponse(
    @SerialName("labels")
    val labels: List<AttendanceLabelSchema>,
)
