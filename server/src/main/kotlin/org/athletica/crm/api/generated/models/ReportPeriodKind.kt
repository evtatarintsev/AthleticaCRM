package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ReportPeriodKind {
    @SerialName("month")
    MONTH,
    @SerialName("last-month")
    LAST_MONTH,
    @SerialName("30d")
    LAST_30_DAYS,
    @SerialName("quarter")
    QUARTER,
    @SerialName("custom")
    CUSTOM,
}
