package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class ClientAttendanceRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("from")
    val from: LocalDate,
    @SerialName("to")
    val to: LocalDate,
)
