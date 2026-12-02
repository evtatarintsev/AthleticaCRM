package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class PublicScheduleResponse(
    @SerialName("today")
    val today: LocalDate,
    @SerialName("periodStart")
    val periodStart: LocalDate,
    @SerialName("periodEnd")
    val periodEnd: LocalDate,
    @SerialName("sessions")
    val sessions: List<PublicScheduleSessionSchema>,
)
