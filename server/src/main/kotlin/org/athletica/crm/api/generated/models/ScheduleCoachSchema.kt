package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId

@Serializable
data class ScheduleCoachSchema(
    @SerialName("id")
    val id: EmployeeId,
    @SerialName("name")
    val name: String,
)
