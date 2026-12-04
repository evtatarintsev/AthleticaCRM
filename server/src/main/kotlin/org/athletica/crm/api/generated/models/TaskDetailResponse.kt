package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.tasks.TaskId
import org.athletica.crm.core.tasks.TaskStatus

@Serializable
data class TaskDetailResponse(
    @SerialName("id")
    val id: TaskId,
    @SerialName("createdBy")
    val createdBy: EmployeeId?,
    @SerialName("createdByName")
    val createdByName: String?,
    @SerialName("assigneeId")
    val assigneeId: EmployeeId?,
    @SerialName("assigneeName")
    val assigneeName: String?,
    @SerialName("clientId")
    val clientId: ClientId?,
    @SerialName("clientName")
    val clientName: String?,
    @SerialName("title")
    val title: String,
    @SerialName("description")
    val description: String,
    @SerialName("status")
    val status: TaskStatus,
    @SerialName("dueDate")
    val dueDate: Instant?,
    @SerialName("dueDateEnd")
    val dueDateEnd: Instant?,
    @SerialName("completedAt")
    val completedAt: Instant?,
    @SerialName("createdAt")
    val createdAt: Instant,
    @SerialName("attachments")
    val attachments: List<UploadResponse>,
)
