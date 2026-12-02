package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId

@Serializable
data class ClientAppScheduleRequest(
    @SerialName("orgId")
    val orgId: OrgId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("weekOf")
    val weekOf: LocalDate? = null,
)
