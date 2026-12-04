package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class BlockEmployeeRequest(
    @SerialName("employeeId")
    val employeeId: EmployeeId,
)
