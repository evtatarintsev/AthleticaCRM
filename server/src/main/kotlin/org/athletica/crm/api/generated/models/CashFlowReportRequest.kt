package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId

@Serializable
data class CashFlowReportRequest(
    @SerialName("from")
    val from: LocalDate,
    @SerialName("to")
    val to: LocalDate,
    @SerialName("cashAccountIds")
    val cashAccountIds: List<CashAccountId> = emptyList(),
)
