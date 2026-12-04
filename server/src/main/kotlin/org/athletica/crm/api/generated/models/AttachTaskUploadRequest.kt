package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.tasks.TaskId

@Serializable
data class AttachTaskUploadRequest(
    @SerialName("taskId")
    val taskId: TaskId,
    @SerialName("uploadId")
    val uploadId: UploadId,
)
