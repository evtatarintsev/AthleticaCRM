package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.BranchId

@Serializable
data class SwitchBranchRequest(
    @SerialName("branchId")
    val branchId: BranchId,
)
