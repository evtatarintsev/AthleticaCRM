package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.permissions.UserPermission

@Serializable
data class UpdateRoleRequest(
    @SerialName("id")
    val id: Uuid,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("permissions")
    val permissions: List<UserPermission>,
)
