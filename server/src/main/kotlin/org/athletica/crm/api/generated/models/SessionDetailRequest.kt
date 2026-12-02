package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class SessionDetailRequest(
    @SerialName("id")
    val id: SessionId,
)
