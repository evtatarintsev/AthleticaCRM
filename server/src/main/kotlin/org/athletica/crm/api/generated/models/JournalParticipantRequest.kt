package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class JournalParticipantRequest(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("clientId")
    val clientId: ClientId,
)
