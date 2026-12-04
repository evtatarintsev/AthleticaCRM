package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class LeadSourceListResponse(
    @SerialName("leadSources")
    val leadSources: List<LeadSourceDetailResponse>,
)
