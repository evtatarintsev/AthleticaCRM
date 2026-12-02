package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class AddClientToGroupsRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("groupIds")
    val groupIds: List<GroupId>,
)
