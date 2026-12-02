package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class GroupRosterResponse(
    @SerialName("clients")
    val clients: List<GroupRosterClient>,
)
