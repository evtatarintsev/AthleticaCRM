package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SessionId

@Serializable
@SerialName("debited")
data class MembershipEventSchemaDebited(
    @SerialName("sessionId")
    val sessionId: SessionId,
    @SerialName("sessionDate")
    val sessionDate: LocalDate,
    @SerialName("debtRepayment")
    val debtRepayment: Boolean,
) : MembershipEventSchema
