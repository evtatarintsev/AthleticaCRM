package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
@SerialName("client")
data class InboxItemSchemaClient(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("clientName")
    val clientName: String,
    @SerialName("lastMessageBody")
    val lastMessageBody: String,
    @SerialName("lastMessageAt")
    val lastMessageAt: String,
    @SerialName("lastMessageDirection")
    val lastMessageDirection: InboxMessageDirectionSchema,
    @SerialName("unreadCount")
    val unreadCount: Int,
) : InboxItemSchema
