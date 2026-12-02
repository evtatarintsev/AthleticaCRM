package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class GroupListItem(
    @SerialName("id")
    val id: GroupId,
    @SerialName("name")
    val name: String,
    @SerialName("schedule")
    val schedule: List<ScheduleSlot>,
    @SerialName("scheduleChangeAt")
    val scheduleChangeAt: LocalDate? = null,
    @SerialName("employees")
    val employees: List<GroupEmployee>,
)
