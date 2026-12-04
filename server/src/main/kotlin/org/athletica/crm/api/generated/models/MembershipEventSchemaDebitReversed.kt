package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
@SerialName("debit_reversed")
data class MembershipEventSchemaDebitReversed(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("sessionDate")
    val sessionDate: LocalDate,
) : MembershipEventSchema
