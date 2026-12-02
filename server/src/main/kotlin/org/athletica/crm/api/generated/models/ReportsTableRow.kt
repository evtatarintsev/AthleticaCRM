package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ReportsTableRow(
    @SerialName("reportId")
    val reportId: String,
    @SerialName("label")
    val label: String,
    @SerialName("value")
    val value: ReportValue,
    @SerialName("base")
    val base: ReportValue?,
    @SerialName("better")
    val better: ReportBetter,
)
