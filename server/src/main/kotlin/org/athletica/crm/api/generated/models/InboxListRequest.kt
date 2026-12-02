package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class InboxListRequest(
    @SerialName("filter")
    val filter: InboxFilterSchema = InboxFilterSchema.ALL,
    @SerialName("limit")
    val limit: Int = 50,
    @SerialName("offset")
    val offset: Int = 0,
)
