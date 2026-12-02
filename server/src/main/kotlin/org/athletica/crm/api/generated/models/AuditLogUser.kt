package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.UserId

@Serializable
data class AuditLogUser(
    @SerialName("id")
    val id: UserId,
    @SerialName("username")
    val username: String,
)
