package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class InboxListResponse(
    @SerialName("items")
    val items: List<InboxItemSchema>,
    @SerialName("total")
    val total: Int,
)
