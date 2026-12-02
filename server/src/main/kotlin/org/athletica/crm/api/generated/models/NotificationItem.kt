package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlin.uuid.Uuid
import kotlinx.serialization.*

@Serializable
data class NotificationItem(
    @SerialName("id")
    val id: Uuid,
    @SerialName("title")
    val title: String,
    @SerialName("body")
    val body: String,
    @SerialName("subject")
    val subject: NotificationSubjectSchema,
    @SerialName("isRead")
    val isRead: Boolean,
    @SerialName("createdAt")
    val createdAt: Instant,
)
