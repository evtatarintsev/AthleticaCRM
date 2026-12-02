package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.ActivationReason

@Serializable
@SerialName("activated")
data class MembershipEventSchemaActivated(
    @SerialName("reason")
    val reason: ActivationReason,
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
) : MembershipEventSchema
