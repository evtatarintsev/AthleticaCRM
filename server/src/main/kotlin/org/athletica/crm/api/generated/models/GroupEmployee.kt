package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.UploadId

@Serializable
data class GroupEmployee(
    @SerialName("id")
    val id: EmployeeId,
    @SerialName("name")
    val name: String,
    @SerialName("avatarId")
    val avatarId: UploadId? = null,
)
