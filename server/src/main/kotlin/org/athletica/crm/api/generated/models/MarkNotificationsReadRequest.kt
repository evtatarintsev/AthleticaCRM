package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class MarkNotificationsReadRequest(
    @SerialName("ids")
    val ids: List<Uuid>,
)
