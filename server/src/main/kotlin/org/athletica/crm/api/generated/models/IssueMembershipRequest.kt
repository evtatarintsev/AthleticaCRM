package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.PositiveInt
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.entityids.TariffPlanId
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.subscription.ActivationMode
import org.athletica.crm.core.subscription.CloseMode
import org.athletica.crm.core.subscription.DurationUnit

@Serializable
data class IssueMembershipRequest(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("tariffPlanId")
    val tariffPlanId: TariffPlanId?,
    @SerialName("name")
    val name: String,
    @SerialName("sessions")
    val sessions: PositiveInt?,
    @SerialName("groupIds")
    val groupIds: List<GroupId>,
    @SerialName("durationValue")
    val durationValue: PositiveInt,
    @SerialName("durationUnit")
    val durationUnit: DurationUnit,
    @SerialName("price")
    val price: Money,
    @SerialName("activationMode")
    val activationMode: ActivationMode,
    @SerialName("activateOn")
    val activateOn: LocalDate? = null,
    @SerialName("activationDeadline")
    val activationDeadline: LocalDate? = null,
    @SerialName("closeMode")
    val closeMode: CloseMode,
    @SerialName("payment")
    val payment: PaymentInput? = null,
)
