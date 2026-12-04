package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class ExtendMembershipRequest(
    @SerialName("membershipId")
    val membershipId: MembershipId,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
)
