package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AuthSessionId
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class TerminateEmployeeSessionRequest(
    @SerialName("employeeId")
    val employeeId: EmployeeId,
    @SerialName("sessionId")
    val sessionId: AuthSessionId,
)
