package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.HallId

@Serializable
data class ScheduleListRequest(
    @SerialName("from")
    val from: LocalDate,
    @SerialName("to")
    val to: LocalDate,
    @SerialName("disciplineIds")
    val disciplineIds: List<DisciplineId> = emptyList(),
    @SerialName("hallIds")
    val hallIds: List<HallId> = emptyList(),
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId> = emptyList(),
    @SerialName("groupIds")
    val groupIds: List<GroupId> = emptyList(),
)
