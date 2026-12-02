package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class UnpaidSessionSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("date")
    val date: LocalDate,
    @SerialName("startTime")
    val startTime: LocalTime,
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("groupName")
    val groupName: String,
)
