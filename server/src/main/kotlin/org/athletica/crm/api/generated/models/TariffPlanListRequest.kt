package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class TariffPlanListRequest(
    @SerialName("includeArchived")
    val includeArchived: Boolean = false,
)
