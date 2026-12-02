package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.attendance.AttendancePresence
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class ClientAppVisitSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("groupName")
    val groupName: String?,
    @SerialName("presence")
    val presence: AttendancePresence,
)
