package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.CloseReason

@Serializable
@SerialName("closed")
data class MembershipStateSchemaClosed(
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("closedOn")
    val closedOn: LocalDate,
    @SerialName("reason")
    val reason: CloseReason,
) : MembershipStateSchema
