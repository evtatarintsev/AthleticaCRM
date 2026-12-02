package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class SetGroupEmployeesRequest(
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId>,
)
