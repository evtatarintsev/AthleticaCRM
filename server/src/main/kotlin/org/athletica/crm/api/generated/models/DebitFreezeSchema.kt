package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class DebitFreezeSchema(
    @SerialName("endDate")
    val endDate: LocalDate,
    @SerialName("reason")
    val reason: String,
)
