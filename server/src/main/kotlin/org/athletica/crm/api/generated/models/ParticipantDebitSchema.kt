package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
data class ParticipantDebitSchema(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("debit")
    val debit: ParticipantDebitStateSchema,
)
