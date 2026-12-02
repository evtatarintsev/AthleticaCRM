package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
data class ClientAppMembershipDebitSchema(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("sessionDate")
    val sessionDate: LocalDate,
    @SerialName("groupName")
    val groupName: String?,
)
