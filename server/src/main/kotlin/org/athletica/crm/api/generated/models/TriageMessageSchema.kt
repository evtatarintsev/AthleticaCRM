package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.InboundReceiptId

@Serializable
data class TriageMessageSchema(
    @SerialName("id")
    val id: InboundReceiptId,
    @SerialName("body")
    val body: String,
    @SerialName("receivedAt")
    val receivedAt: String,
)
