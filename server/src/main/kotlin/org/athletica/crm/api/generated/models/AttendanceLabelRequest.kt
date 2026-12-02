package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AttendanceLabelId

@Serializable
data class AttendanceLabelRequest(
    @SerialName("id")
    val id: AttendanceLabelId,
)
