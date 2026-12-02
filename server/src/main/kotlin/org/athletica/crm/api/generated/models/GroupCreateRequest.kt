package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class GroupCreateRequest(
    @SerialName("id")
    val id: GroupId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("disciplineIds")
    val disciplineIds: List<DisciplineId> = emptyList(),
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId> = emptyList(),
    @SerialName("shownInWidgets")
    val shownInWidgets: Boolean = true,
)
