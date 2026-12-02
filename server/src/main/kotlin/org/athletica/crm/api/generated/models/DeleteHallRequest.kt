package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.HallId

@Serializable
data class DeleteHallRequest(
    @SerialName("ids")
    val ids: List<HallId>,
)
