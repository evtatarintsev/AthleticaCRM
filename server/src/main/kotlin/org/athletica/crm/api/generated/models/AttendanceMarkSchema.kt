package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class AttendanceMarkSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("presence")
    val presence: AttendancePresence,
    @SerialName("labels")
    val labels: List<AttendanceLabelSchema>,
)
