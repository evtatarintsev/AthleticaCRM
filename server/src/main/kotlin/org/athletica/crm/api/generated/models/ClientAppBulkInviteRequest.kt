package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class ClientAppBulkInviteRequest(
    @SerialName("groupIds")
    val groupIds: List<GroupId>? = null,
)
