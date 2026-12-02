package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class DeliveryStateSchema {
    @SerialName("PENDING")
    PENDING,
    @SerialName("SENT")
    SENT,
    @SerialName("FAILED")
    FAILED,
}
