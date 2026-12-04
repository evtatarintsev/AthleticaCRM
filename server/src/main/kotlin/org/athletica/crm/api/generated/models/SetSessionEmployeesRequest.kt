package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class SetSessionEmployeesRequest(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("employeeIds")
    val employeeIds: List<EmployeeId>,
)
