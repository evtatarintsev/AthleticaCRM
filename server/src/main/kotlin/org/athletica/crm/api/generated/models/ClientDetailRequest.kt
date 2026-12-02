package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class ClientDetailRequest(
    @SerialName("id")
    val id: ClientId,
)
