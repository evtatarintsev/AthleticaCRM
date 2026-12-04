package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class TariffPlanListResponse(
    @SerialName("tariffs")
    val tariffs: List<TariffPlanSchema>,
)
