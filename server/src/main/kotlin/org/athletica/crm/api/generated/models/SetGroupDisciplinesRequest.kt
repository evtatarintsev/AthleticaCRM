package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.GroupId

@Serializable
data class SetGroupDisciplinesRequest(
    @SerialName("groupId")
    val groupId: GroupId,
    @SerialName("disciplineIds")
    val disciplineIds: List<DisciplineId>,
)
