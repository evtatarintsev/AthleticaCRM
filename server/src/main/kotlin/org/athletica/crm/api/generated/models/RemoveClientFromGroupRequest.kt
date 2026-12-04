package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class RemoveClientFromGroupRequest(
    @SerialName("clientIds")
    val clientIds: List<ClientId>,
    @SerialName("groupId")
    val groupId: GroupId,
)
