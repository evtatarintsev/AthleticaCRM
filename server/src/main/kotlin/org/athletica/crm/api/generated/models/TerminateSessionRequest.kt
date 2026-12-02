package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AuthSessionId

@Serializable
data class TerminateSessionRequest(
    @SerialName("sessionId")
    val sessionId: AuthSessionId,
)
