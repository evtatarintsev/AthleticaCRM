package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class ClientListMembership(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("name")
    val name: String,
    @SerialName("sessionsTotal")
    val sessionsTotal: Int?,
    @SerialName("sessionsRemaining")
    val sessionsRemaining: Int?,
    @SerialName("state")
    val state: ClientListMembershipState,
)
