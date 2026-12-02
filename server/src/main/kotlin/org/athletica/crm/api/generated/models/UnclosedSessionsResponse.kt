package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class UnclosedSessionsResponse(
    @SerialName("sessions")
    val sessions: List<UnclosedSessionItem>,
    @SerialName("total")
    val total: Int,
)
