package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class RepayDebtRequest(
    @SerialName("membershipId")
    val membershipId: MembershipId,
    @SerialName("sessionIds")
    val sessionIds: List<SessionId>,
)
