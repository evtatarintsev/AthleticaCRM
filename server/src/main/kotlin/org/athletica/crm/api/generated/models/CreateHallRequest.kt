package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.HallId

@Serializable
data class CreateHallRequest(
    @SerialName("id")
    val id: HallId,
    @SerialName("name")
    val name: NonBlankName,
)
