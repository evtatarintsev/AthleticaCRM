package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.BranchId

@Serializable
data class BranchCreateRequest(
    @SerialName("id")
    val id: BranchId,
    @SerialName("name")
    val name: NonBlankName,
)
