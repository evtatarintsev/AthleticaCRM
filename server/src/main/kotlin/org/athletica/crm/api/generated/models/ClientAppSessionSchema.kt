package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientAppSessionId

@Serializable
data class ClientAppSessionSchema(
    @SerialName("id")
    val id: ClientAppSessionId,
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
