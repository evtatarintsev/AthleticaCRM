package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.EndingSoonReason
import org.athletica.crm.core.subscription.TermPosition

@Serializable
@SerialName("active")
data class MembershipStateSchemaActive(
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("termPosition")
    val termPosition: TermPosition,
    @SerialName("endingSoon")
    val endingSoon: List<EndingSoonReason>,
    @SerialName("closePending")
    val closePending: Boolean,
    @SerialName("freeze")
    val freeze: MembershipFreezeSchema?,
) : MembershipStateSchema
