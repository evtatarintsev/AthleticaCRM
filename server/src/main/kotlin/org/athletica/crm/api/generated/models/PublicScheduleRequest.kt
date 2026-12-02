package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class PublicScheduleRequest(
    @SerialName("key")
    val key: String,
    @SerialName("from")
    val from: LocalDate? = null,
    @SerialName("to")
    val to: LocalDate? = null,
)
