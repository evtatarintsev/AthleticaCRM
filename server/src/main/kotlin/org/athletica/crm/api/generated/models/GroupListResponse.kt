package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class GroupListResponse(
    @SerialName("groups")
    val groups: List<GroupListItem>,
    @SerialName("total")
    val total: Int,
)
