package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId

@Serializable
@SerialName("client")
data class NotificationSubjectSchemaClient(
    @SerialName("id")
    val id: ClientId,
) : NotificationSubjectSchema
