package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.subscription.EndingSoonReason

@Serializable
data class ClientAppMembershipSchema(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("name")
    val name: String,
    @SerialName("state")
    val state: ClientAppMembershipState,
    @SerialName("sessionsTotal")
    val sessionsTotal: Int?,
    @SerialName("sessionsRemaining")
    val sessionsRemaining: Int?,
    @SerialName("startDate")
    val startDate: LocalDate?,
    @SerialName("endDate")
    val endDate: LocalDate?,
    @SerialName("activateOn")
    val activateOn: LocalDate?,
    @SerialName("endingSoon")
    val endingSoon: List<EndingSoonReason>,
    @SerialName("ended")
    val ended: Boolean,
    @SerialName("freeze")
    val freeze: ClientAppMembershipFreezeSchema?,
    @SerialName("closedOn")
    val closedOn: LocalDate?,
    @SerialName("debits")
    val debits: List<ClientAppMembershipDebitSchema>,
)
