package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
@SerialName("revoked")
data class MembershipStateSchemaRevoked(
    @SerialName("startDate")
    val startDate: LocalDate?,
    @SerialName("endDate")
    val endDate: LocalDate?,
) : MembershipStateSchema
