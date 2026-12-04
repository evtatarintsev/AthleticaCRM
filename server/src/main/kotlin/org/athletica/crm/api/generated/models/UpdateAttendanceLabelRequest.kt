package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AttendanceLabelId

@Serializable
data class UpdateAttendanceLabelRequest(
    @SerialName("id")
    val id: AttendanceLabelId,
    @SerialName("name")
    val name: String,
    @SerialName("position")
    val position: Int,
)
