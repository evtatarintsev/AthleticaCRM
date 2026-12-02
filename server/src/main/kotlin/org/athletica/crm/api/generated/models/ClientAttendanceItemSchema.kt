package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class ClientAttendanceItemSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("group")
    val group: ScheduleGroupSchema,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("presence")
    val presence: AttendancePresence,
    @SerialName("labels")
    val labels: List<AttendanceLabelSchema>,
)
