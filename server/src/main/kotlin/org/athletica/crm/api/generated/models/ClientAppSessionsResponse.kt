package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppSessionsResponse(
    @SerialName("sessions")
    val sessions: List<ClientAppSessionSchema>,
    @SerialName("phone")
    val phone: String,
)
