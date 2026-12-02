package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class MembershipHistoryRequest(
    @SerialName("membershipId")
    val membershipId: MembershipId,
)
