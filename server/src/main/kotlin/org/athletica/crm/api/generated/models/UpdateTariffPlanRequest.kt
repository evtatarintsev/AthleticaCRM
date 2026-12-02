package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.PositiveInt
import org.athletica.crm.core.entityids.TariffPlanId
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.subscription.DurationUnit

@Serializable
data class UpdateTariffPlanRequest(
    @SerialName("id")
    val id: TariffPlanId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("sessions")
    val sessions: PositiveInt?,
    @SerialName("durationValue")
    val durationValue: PositiveInt,
    @SerialName("durationUnit")
    val durationUnit: DurationUnit,
    @SerialName("price")
    val price: Money,
)
