package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.UnfreezeReason

@Serializable
@SerialName("unfrozen")
data class MembershipEventSchemaUnfrozen(
    @SerialName("reason")
    val reason: UnfreezeReason,
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("membershipEndDate")
    val membershipEndDate: LocalDate,
) : MembershipEventSchema
