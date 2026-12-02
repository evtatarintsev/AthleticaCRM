package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAttendanceResponse(
    @SerialName("items")
    val items: List<ClientAttendanceItemSchema>,
)
