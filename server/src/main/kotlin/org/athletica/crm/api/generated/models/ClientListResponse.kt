package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientListResponse(
    @SerialName("clients")
    val clients: List<ClientListItem>,
    @SerialName("total")
    val total: Int,
)
