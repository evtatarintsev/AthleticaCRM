package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.core.sessions.SessionStatus

@Serializable
data class ClientAppScheduleSessionSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("groupName")
    val groupName: String?,
    @SerialName("hallName")
    val hallName: String,
    @SerialName("coaches")
    val coaches: List<String>,
    @SerialName("status")
    val status: SessionStatus,
    @SerialName("movedFrom")
    val movedFrom: ClientAppMovedFromSchema?,
    @SerialName("hasStarted")
    val hasStarted: Boolean,
    @SerialName("absenceNoticeAt")
    val absenceNoticeAt: Instant?,
)
