package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*

@Serializable
data class PublicScheduleSessionSchema(
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("groupName")
    val groupName: String,
    @SerialName("hall")
    val hall: String?,
    @SerialName("disciplines")
    val disciplines: List<String>?,
    @SerialName("coaches")
    val coaches: List<String>?,
    @SerialName("cancelled")
    val cancelled: Boolean,
)
