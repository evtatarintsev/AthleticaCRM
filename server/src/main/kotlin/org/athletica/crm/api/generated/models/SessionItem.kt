package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.AuthSessionId

@Serializable
data class SessionItem(
    @SerialName("id")
    val id: AuthSessionId,
    @SerialName("browser")
    val browser: String?,
    @SerialName("os")
    val os: String?,
    @SerialName("platform")
    val platform: DevicePlatform,
    @SerialName("ip")
    val ip: String?,
    @SerialName("createdAt")
    val createdAt: Instant,
    @SerialName("lastSeenAt")
    val lastSeenAt: Instant,
    @SerialName("current")
    val current: Boolean,
)
