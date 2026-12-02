package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class GroupListRequest(
    @SerialName("name")
    val name: String? = null,
    @SerialName("disciplineIds")
    val disciplineIds: List<DisciplineId> = emptyList(),
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId> = emptyList(),
)
