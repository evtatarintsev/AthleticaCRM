package org.athletica.crm.api.generated.models

import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class AuditLogItem(
    @SerialName("id")
    val id: Uuid,
    @SerialName("userId")
    val userId: Uuid?,
    @SerialName("username")
    val username: String,
    @SerialName("actionType")
    val actionType: String,
    @SerialName("description")
    val description: String,
    @SerialName("entityType")
    val entityType: String?,
    @SerialName("entityId")
    val entityId: Uuid?,
    @SerialName("subject")
    val subject: AuditLogSubject?,
    @SerialName("data")
    val data: String?,
    @SerialName("ipAddress")
    val ipAddress: String?,
    @SerialName("createdAt")
    val createdAt: String,
)
