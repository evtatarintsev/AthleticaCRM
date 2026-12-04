package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class UnclosedSessionItem(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("groupName")
    val groupName: String,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("hallName")
    val hallName: String,
)
