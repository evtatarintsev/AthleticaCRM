package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.TariffPlanId

@Serializable
data class ArchiveTariffPlanRequest(
    @SerialName("id")
    val id: TariffPlanId,
    @SerialName("archived")
    val archived: Boolean,
)
