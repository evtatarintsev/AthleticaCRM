package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.clientapp.ClientAppAccessStatus

@Serializable
data class ClientAppPhoneAccessSchema(
    @SerialName("phone")
    val phone: String,
    @SerialName("status")
    val status: ClientAppAccessStatus,
    @SerialName("invitedAt")
    val invitedAt: Instant?,
    @SerialName("inviteChannel")
    val inviteChannel: String?,
    @SerialName("statusChangedAt")
    val statusChangedAt: Instant?,
    @SerialName("lastSeenAt")
    val lastSeenAt: Instant?,
    @SerialName("remindAvailableAt")
    val remindAvailableAt: Instant?,
)
