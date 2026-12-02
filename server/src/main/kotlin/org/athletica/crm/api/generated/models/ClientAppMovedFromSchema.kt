package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*

@Serializable
data class ClientAppMovedFromSchema(
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
)
