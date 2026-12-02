package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class TodaySessionsResponse(
    @SerialName("date")
    val date: LocalDate,
    @SerialName("sessions")
    val sessions: List<TodaySessionItem>,
)
