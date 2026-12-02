package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class UnclosedSessionsRequest(
    @SerialName("limit")
    val limit: Int = 10,
)
