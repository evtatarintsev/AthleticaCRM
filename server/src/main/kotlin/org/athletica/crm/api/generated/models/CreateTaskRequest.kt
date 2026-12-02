package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.tasks.TaskId

@Serializable
data class CreateTaskRequest(
    @SerialName("id")
    val id: TaskId,
    @SerialName("title")
    val title: NonBlankName,
    @SerialName("description")
    val description: String,
    @SerialName("clientId")
    val clientId: ClientId?,
    @SerialName("dueDate")
    val dueDate: Instant?,
    @SerialName("dueDateEnd")
    val dueDateEnd: Instant?,
    @SerialName("assigneeId")
    val assigneeId: EmployeeId? = null,
)
