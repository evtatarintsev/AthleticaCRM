package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.tasks.TaskId

@Serializable
data class AssignTaskRequest(
    @SerialName("taskIds")
    val taskIds: List<TaskId>,
    @SerialName("assigneeId")
    val assigneeId: EmployeeId,
)
