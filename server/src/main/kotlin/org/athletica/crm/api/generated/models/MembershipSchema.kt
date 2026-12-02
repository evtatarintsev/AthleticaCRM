package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.MembershipId
import org.athletica.crm.core.entityids.TariffPlanId
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.subscription.ActivationMode
import org.athletica.crm.core.subscription.CloseMode
import org.athletica.crm.core.subscription.DurationUnit

@Serializable
data class MembershipSchema(
    @SerialName("id")
    val id: MembershipId,
    @SerialName("name")
    val name: String,
    @SerialName("tariffPlanId")
    val tariffPlanId: TariffPlanId?,
    @SerialName("sessionsTotal")
    val sessionsTotal: Int?,
    @SerialName("sessionsRemaining")
    val sessionsRemaining: Int?,
    @SerialName("durationValue")
    val durationValue: Int,
    @SerialName("durationUnit")
    val durationUnit: DurationUnit,
    @SerialName("price")
    val price: Money,
    @SerialName("activationMode")
    val activationMode: ActivationMode,
    @SerialName("activationDeadline")
    val activationDeadline: LocalDate?,
    @SerialName("closeMode")
    val closeMode: CloseMode,
    @SerialName("issuedOn")
    val issuedOn: LocalDate,
    @SerialName("groups")
    val groups: List<MembershipGroupSchema>,
    @SerialName("state")
    val state: MembershipStateSchema,
    @SerialName("sale")
    val sale: MembershipSaleSchema,
)
