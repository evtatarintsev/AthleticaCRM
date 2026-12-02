package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DisciplineId

@Serializable
data class DisciplineDetailResponse(
    @SerialName("id")
    val id: DisciplineId,
    @SerialName("name")
    val name: String,
)
