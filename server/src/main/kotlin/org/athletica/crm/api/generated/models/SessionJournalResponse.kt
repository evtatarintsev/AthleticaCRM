package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.sessions.SessionStatus

@Serializable
data class SessionJournalResponse(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("group")
    val group: ScheduleGroupSchema,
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
    @SerialName("status")
    val status: SessionStatus,
    @SerialName("hasStarted")
    val hasStarted: Boolean,
    @SerialName("participants")
    val participants: List<JournalParticipantSchema>,
)
