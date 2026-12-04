package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class TaskListResponse(
    @SerialName("tasks")
    val tasks: List<TaskListItemSchema>,
    @SerialName("total")
    val total: Int,
)
