package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ChannelIntegrationId

@Serializable
data class ClientChannelSchema(
    @SerialName("id")
    val id: ChannelIntegrationId,
    @SerialName("name")
    val name: String,
    @SerialName("provider")
    val provider: ChannelProviderSchema,
    @SerialName("available")
    val available: Boolean,
    @SerialName("contacts")
    val contacts: List<ClientContactSchema>,
)
