package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppInvitePreviewResponse(
    @SerialName("ready")
    val ready: Int,
    @SerialName("withoutPhone")
    val withoutPhone: Int,
)
