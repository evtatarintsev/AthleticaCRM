package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class CashFlowReportResponse(
    @SerialName("months")
    val months: List<String>,
    @SerialName("rows")
    val rows: List<CashFlowRow>,
    @SerialName("opening")
    val opening: Money,
    @SerialName("closing")
    val closing: Money,
    @SerialName("receipts")
    val receipts: Money,
    @SerialName("expenses")
    val expenses: Money,
)
