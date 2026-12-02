package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class CloseMembershipRequest(
    @SerialName("membershipId")
    val membershipId: MembershipId,
)
