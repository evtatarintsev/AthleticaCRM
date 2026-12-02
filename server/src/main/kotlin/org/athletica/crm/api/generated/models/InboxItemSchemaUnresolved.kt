package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
@SerialName("unresolved")
data class InboxItemSchemaUnresolved(
    @SerialName("integrationId")
    val integrationId: ChannelIntegrationId,
    @SerialName("channelName")
    val channelName: String,
    @SerialName("address")
    val address: String,
    @SerialName("displayName")
    val displayName: String,
    @SerialName("username")
    val username: String?,
    @SerialName("phone")
    val phone: String?,
    @SerialName("unresolvedCount")
    val unresolvedCount: Int,
    @SerialName("lastMessageBody")
    val lastMessageBody: String,
    @SerialName("lastMessageAt")
    val lastMessageAt: String,
) : InboxItemSchema
