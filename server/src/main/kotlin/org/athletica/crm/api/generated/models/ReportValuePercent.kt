package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("percent")
data class ReportValuePercent(
    @SerialName("share")
    val share: Double,
) : ReportValue
