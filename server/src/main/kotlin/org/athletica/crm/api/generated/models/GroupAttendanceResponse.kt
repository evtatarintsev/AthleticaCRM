package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class GroupAttendanceResponse(
    @SerialName("sessions")
    val sessions: List<AttendanceSessionSchema>,
    @SerialName("participants")
    val participants: List<GroupAttendanceRowSchema>,
)
