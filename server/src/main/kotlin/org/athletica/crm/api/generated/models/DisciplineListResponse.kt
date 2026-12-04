package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class DisciplineListResponse(
    @SerialName("disciplines")
    val disciplines: List<DisciplineDetailResponse>,
)
