package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("debited")
data class ParticipantDebitStateSchemaDebited(
    @SerialName("membership")
    val membership: DebitMembershipSchema,
) : ParticipantDebitStateSchema
