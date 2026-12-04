package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppBulkInviteResponse(
    @SerialName("invited")
    val invited: Int,
    @SerialName("notified")
    val notified: Boolean,
)
