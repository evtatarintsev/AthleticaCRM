package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
@SerialName("client_created")
data class AssistantBlockClientCreated(
    @SerialName("clientId")
    val clientId: ClientId,
) : AssistantBlock
