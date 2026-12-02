package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class UnpaidSessionsResponse(
    @SerialName("sessions")
    val sessions: List<UnpaidSessionSchema>,
)
