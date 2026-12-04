package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.TariffPlanId
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.subscription.DurationUnit

@Serializable
data class TariffPlanSchema(
    @SerialName("id")
    val id: TariffPlanId,
    @SerialName("name")
    val name: String,
    @SerialName("sessions")
    val sessions: Int?,
    @SerialName("durationValue")
    val durationValue: Int,
    @SerialName("durationUnit")
    val durationUnit: DurationUnit,
    @SerialName("price")
    val price: Money,
    @SerialName("archived")
    val archived: Boolean,
)
