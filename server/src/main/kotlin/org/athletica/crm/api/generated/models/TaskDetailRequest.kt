package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.tasks.TaskId

@Serializable
data class TaskDetailRequest(
    @SerialName("taskId")
    val taskId: TaskId,
)
