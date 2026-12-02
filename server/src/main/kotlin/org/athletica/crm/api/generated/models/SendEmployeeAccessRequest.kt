package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class SendEmployeeAccessRequest(
    @SerialName("employeeId")
    val employeeId: EmployeeId,
    @SerialName("email")
    val email: String,
    @SerialName("password")
    val password: String,
)
