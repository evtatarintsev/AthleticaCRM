package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.core.tasks.TaskStatus

@Serializable
data class TaskListItemSchema(
    @SerialName("id")
    val id: TaskId,
    @SerialName("title")
    val title: String,
    @SerialName("assigneeId")
    val assigneeId: EmployeeId?,
    @SerialName("assigneeName")
    val assigneeName: String?,
    @SerialName("clientId")
    val clientId: ClientId?,
    @SerialName("clientName")
    val clientName: String?,
    @SerialName("status")
    val status: TaskStatus,
    @SerialName("dueDate")
    val dueDate: Instant?,
    @SerialName("dueDateEnd")
    val dueDateEnd: Instant?,
)
