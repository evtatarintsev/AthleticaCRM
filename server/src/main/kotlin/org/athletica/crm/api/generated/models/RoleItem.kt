package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.permissions.UserPermission

@Serializable
data class RoleItem(
    @SerialName("id")
    val id: Uuid,
    @SerialName("name")
    val name: String,
    @SerialName("permissions")
    val permissions: List<UserPermission>,
)
