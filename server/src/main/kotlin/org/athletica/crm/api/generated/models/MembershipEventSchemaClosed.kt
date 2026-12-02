package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.CloseReason

@Serializable
@SerialName("closed")
data class MembershipEventSchemaClosed(
    @SerialName("reason")
    val reason: CloseReason,
    @SerialName("closedOn")
    val closedOn: LocalDate,
) : MembershipEventSchema
