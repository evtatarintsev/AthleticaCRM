package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
@SerialName("amount")
data class ReportValueAmount(
    @SerialName("amount")
    val amount: Money,
) : ReportValue
