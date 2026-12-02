package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class GroupSessionsResponse(
    @SerialName("sessions")
    val sessions: List<GroupSessionSchema>,
    @SerialName("last")
    val last: GroupSessionSchema?,
    @SerialName("next")
    val next: GroupSessionSchema?,
)
