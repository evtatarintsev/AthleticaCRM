package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.MessageId

@Serializable
@SerialName("outbound")
data class MessageSchemaOutbound(
    @SerialName("id")
    val id: MessageId,
    @SerialName("body")
    val body: String,
    @SerialName("createdAt")
    val createdAt: String,
    @SerialName("authorEmployeeId")
    val authorEmployeeId: EmployeeId?,
    @SerialName("deliveries")
    val deliveries: List<DeliverySchema>,
) : MessageSchema
