package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.core.tasks.TaskStatus

@Serializable
data class UpdateTaskStatusRequest(
    @SerialName("taskIds")
    val taskIds: List<TaskId>,
    @SerialName("status")
    val status: TaskStatus,
)
