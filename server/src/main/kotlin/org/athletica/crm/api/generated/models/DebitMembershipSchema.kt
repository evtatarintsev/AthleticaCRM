package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class DebitMembershipSchema(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("name")
    val name: String,
    @SerialName("sessionsRemaining")
    val sessionsRemaining: Int?,
    @SerialName("sessionsTotal")
    val sessionsTotal: Int?,
)
