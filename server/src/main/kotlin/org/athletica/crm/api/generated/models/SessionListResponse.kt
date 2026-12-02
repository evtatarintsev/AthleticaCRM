package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SessionListResponse(
    @SerialName("items")
    val items: List<SessionItem>,
)
