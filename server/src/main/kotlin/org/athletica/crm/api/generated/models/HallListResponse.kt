package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class HallListResponse(
    @SerialName("halls")
    val halls: List<HallDetailResponse>,
)
