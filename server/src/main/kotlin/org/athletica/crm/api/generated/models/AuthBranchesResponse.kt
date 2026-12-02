package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class AuthBranchesResponse(
    @SerialName("branches")
    val branches: List<BranchDetailResponse>,
)
