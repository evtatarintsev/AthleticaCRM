package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendanceLabelScope
import org.athletica.crm.core.entityids.AttendanceLabelId

@Serializable
data class AttendanceLabelSchema(
    @SerialName("id")
    val id: AttendanceLabelId,
    @SerialName("name")
    val name: String,
    @SerialName("scope")
    val scope: AttendanceLabelScope,
    @SerialName("position")
    val position: Int,
    @SerialName("isArchived")
    val isArchived: Boolean,
)
