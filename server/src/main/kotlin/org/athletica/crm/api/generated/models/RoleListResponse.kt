package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class RoleListResponse(
    @SerialName("roles")
    val roles: List<RoleItem>,
)
