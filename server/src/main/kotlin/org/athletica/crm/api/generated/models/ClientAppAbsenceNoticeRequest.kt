package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class ClientAppAbsenceNoticeRequest(
    @SerialName("orgId")
    val orgId: OrgId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("sessionId")
    val sessionId: SessionId,
)
