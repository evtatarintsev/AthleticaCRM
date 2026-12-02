package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class ClientAppScheduleResponse(
    @SerialName("weekStart")
    val weekStart: LocalDate,
    @SerialName("today")
    val today: LocalDate,
    @SerialName("sessions")
    val sessions: List<ClientAppScheduleSessionSchema>,
    @SerialName("next")
    val next: ClientAppScheduleSessionSchema?,
)
