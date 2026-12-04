package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.sessions.SessionStatus

@Serializable
data class GroupSessionSchema(
    @SerialName("id")
    val id: SessionId,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("hall")
    val hall: ScheduleHallSchema,
    @SerialName("coaches")
    val coaches: List<ScheduleCoachSchema>,
    @SerialName("coachesOverridden")
    val coachesOverridden: Boolean,
    @SerialName("status")
    val status: SessionStatus,
    @SerialName("rescheduledFrom")
    val rescheduledFrom: LocalDate?,
    @SerialName("isManual")
    val isManual: Boolean,
    @SerialName("attendance")
    val attendance: GroupSessionAttendanceSchema?,
)
