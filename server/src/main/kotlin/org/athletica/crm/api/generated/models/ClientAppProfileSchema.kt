package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

@Serializable
data class ClientAppProfileSchema(
    @SerialName("orgId")
    val orgId: OrgId,
    @SerialName("orgName")
    val orgName: String,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("clientName")
    val clientName: String,
)
