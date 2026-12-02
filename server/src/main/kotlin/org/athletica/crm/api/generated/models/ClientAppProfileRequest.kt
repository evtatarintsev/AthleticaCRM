package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

@Serializable
data class ClientAppProfileRequest(
    @SerialName("orgId")
    val orgId: OrgId,
    @SerialName("clientId")
    val clientId: ClientId,
)
