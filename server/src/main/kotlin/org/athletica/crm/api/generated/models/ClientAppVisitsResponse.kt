package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class ClientAppVisitsResponse(
    @SerialName("monthStart")
    val monthStart: LocalDate,
    @SerialName("visits")
    val visits: List<ClientAppVisitSchema>,
    @SerialName("presentCount")
    val presentCount: Int,
    @SerialName("planned")
    val planned: List<LocalDate>,
    @SerialName("today")
    val today: LocalDate,
)
