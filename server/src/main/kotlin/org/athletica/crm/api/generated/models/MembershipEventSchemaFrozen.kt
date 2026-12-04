package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("frozen")
data class MembershipEventSchemaFrozen(
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
    @SerialName("membershipEndDate")
    val membershipEndDate: LocalDate,
) : MembershipEventSchema
