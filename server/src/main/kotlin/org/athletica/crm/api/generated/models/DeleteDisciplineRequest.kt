package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DisciplineId

@Serializable
data class DeleteDisciplineRequest(
    @SerialName("ids")
    val ids: List<DisciplineId>,
)
