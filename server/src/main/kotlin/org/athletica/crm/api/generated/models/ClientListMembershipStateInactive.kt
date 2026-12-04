package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.subscription.ActivationMode

@Serializable
@SerialName("inactive")
data class ClientListMembershipStateInactive(
    @SerialName("activationMode")
    val activationMode: ActivationMode,
    @SerialName("activateOn")
    val activateOn: LocalDate?,
) : ClientListMembershipState
