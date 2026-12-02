package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("will_debit")
data class ParticipantDebitStateSchemaWillDebit(
    @SerialName("membership")
    val membership: DebitMembershipSchema,
    @SerialName("activates")
    val activates: Boolean,
    @SerialName("freeze")
    val freeze: DebitFreezeSchema?,
) : ParticipantDebitStateSchema
