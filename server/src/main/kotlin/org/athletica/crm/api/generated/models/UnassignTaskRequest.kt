package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.tasks.TaskId

@Serializable
data class UnassignTaskRequest(
    @SerialName("taskIds")
    val taskIds: List<TaskId>,
)
