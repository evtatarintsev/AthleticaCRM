package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class TodaySessionItem(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("groupName")
    val groupName: String,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("endTime")
    val endTime: LocalTime,
    @SerialName("hallName")
    val hallName: String,
)
