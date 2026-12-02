package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class SessionDebitPreviewRequest(
    @SerialName("sessionId")
    val sessionId: SessionId,
)
