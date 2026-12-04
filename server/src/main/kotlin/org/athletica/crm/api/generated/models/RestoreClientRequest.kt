package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class RestoreClientRequest(
    @SerialName("clientIds")
    val clientIds: List<ClientId>,
)
