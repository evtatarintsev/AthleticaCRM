package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
@SerialName("count")
data class ReportValueCount(
    @SerialName("count")
    val count: Long,
) : ReportValue
