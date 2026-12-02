package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class AuditLogSubject(
    @SerialName("type")
    val type: String,
    @SerialName("id")
    val id: Uuid,
    @SerialName("title")
    val title: String,
    @SerialName("isAvailable")
    val isAvailable: Boolean,
    @SerialName("targetId")
    val targetId: Uuid? = null,
)
