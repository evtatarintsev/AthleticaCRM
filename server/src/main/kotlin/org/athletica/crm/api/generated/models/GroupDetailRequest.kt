package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class GroupDetailRequest(
    @SerialName("id")
    val id: GroupId,
)
