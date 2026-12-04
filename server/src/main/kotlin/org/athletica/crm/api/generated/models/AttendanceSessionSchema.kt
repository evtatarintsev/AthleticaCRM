package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class AttendanceSessionSchema(
    @SerialName("id")
    val id: SessionId,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
)
