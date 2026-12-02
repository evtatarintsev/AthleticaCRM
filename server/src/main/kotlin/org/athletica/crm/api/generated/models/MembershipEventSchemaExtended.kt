package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("extended")
data class MembershipEventSchemaExtended(
    @SerialName("previousEndDate")
    val previousEndDate: LocalDate,
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
) : MembershipEventSchema
