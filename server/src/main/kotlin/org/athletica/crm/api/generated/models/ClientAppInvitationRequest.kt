package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.OrgId

@Serializable
data class ClientAppInvitationRequest(
    @SerialName("orgId")
    val orgId: OrgId,
)
