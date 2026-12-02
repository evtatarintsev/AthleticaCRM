package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class MembershipGroupSchema(
    @SerialName("id")
    val id: GroupId,
    @SerialName("name")
    val name: String,
)
