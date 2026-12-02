package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.ActivationMode
import org.athletica.crm.core.subscription.CloseMode

@Serializable
@SerialName("issued")
data class MembershipEventSchemaIssued(
    @SerialName("activationMode")
    val activationMode: ActivationMode,
    @SerialName("activateOn")
    val activateOn: LocalDate?,
    @SerialName("activationDeadline")
    val activationDeadline: LocalDate?,
    @SerialName("closeMode")
    val closeMode: CloseMode,
) : MembershipEventSchema
