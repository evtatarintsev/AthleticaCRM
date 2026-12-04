package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class NotificationsResponse(
    @SerialName("notifications")
    val notifications: List<NotificationItem>,
    @SerialName("unreadCount")
    val unreadCount: Int,
)
