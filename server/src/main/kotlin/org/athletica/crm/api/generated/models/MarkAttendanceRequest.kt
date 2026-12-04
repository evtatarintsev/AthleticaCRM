package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.entityids.AttendanceLabelId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class MarkAttendanceRequest(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("presence")
    val presence: AttendancePresence?,
    @SerialName("labelIds")
    val labelIds: List<AttendanceLabelId> = emptyList(),
)
