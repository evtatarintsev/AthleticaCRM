package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.subscription.FreezeStatus

@Serializable
data class MembershipFreezeSchema(
    @SerialName("startDate")
    val startDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
    @SerialName("frozenBy")
    val frozenBy: EmployeeId?,
    @SerialName("status")
    val status: FreezeStatus,
)
