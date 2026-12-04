package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ScheduleListResponse(
    @SerialName("sessions")
    val sessions: List<ScheduleSessionSchema>,
)
