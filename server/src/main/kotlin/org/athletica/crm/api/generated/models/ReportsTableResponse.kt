package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.DateRange

@Serializable
data class ReportsTableResponse(
    @SerialName("period")
    val period: DateRange,
    @SerialName("basePeriod")
    val basePeriod: DateRange,
    @SerialName("rows")
    val rows: List<ReportsTableRow>,
)
