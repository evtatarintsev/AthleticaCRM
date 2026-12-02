package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AuditLogUsersResponse(
    @SerialName("items")
    val items: List<AuditLogUser>,
)
