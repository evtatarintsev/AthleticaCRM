package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class GroupAttendanceRequest(
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("from")
    val from: LocalDate,
    @SerialName("to")
    val to: LocalDate,
)
