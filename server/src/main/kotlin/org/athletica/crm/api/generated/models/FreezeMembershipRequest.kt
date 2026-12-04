package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId

@Serializable
data class FreezeMembershipRequest(
    @SerialName("membershipId")
    val membershipId: MembershipId,
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
)
