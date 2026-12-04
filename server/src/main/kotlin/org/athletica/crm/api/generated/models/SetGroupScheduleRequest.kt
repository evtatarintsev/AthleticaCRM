package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class SetGroupScheduleRequest(
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("effectiveFrom")
    val effectiveFrom: LocalDate? = null,
    @SerialName("slots")
    val slots: List<ScheduleSlot> = emptyList(),
)
