package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.subscription.EndingSoonReason

@Serializable
data class GroupRosterMembership(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("name")
    val name: String,
    @SerialName("activated")
    val activated: Boolean,
    @SerialName("sessionsTotal")
    val sessionsTotal: Int?,
    @SerialName("sessionsRemaining")
    val sessionsRemaining: Int?,
    @SerialName("endDate")
    val endDate: LocalDate?,
    @SerialName("endingSoon")
    val endingSoon: List<EndingSoonReason>,
    @SerialName("closePending")
    val closePending: Boolean,
)
