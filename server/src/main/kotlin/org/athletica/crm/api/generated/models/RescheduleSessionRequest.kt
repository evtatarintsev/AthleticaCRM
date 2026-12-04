package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.HallId

@Serializable
data class RescheduleSessionRequest(
    @SerialName("newDate")
    val newDate: LocalDate,
    @SerialName("newStartTime")
    val newStartTime: LocalTime,
    @SerialName("newEndTime")
    val newEndTime: LocalTime,
    @SerialName("newHallId")
    val newHallId: HallId,
)
