package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientAppSessionId

@Serializable
data class ClientAppTerminateSessionRequest(
    @SerialName("sessionId")
    val sessionId: ClientAppSessionId,
)
