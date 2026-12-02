package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class BranchListResponse(
    @SerialName("branches")
    val branches: List<BranchDetailResponse>,
)
