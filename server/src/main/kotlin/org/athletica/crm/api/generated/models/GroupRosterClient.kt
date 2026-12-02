package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.money.Money

@Serializable
data class GroupRosterClient(
    @SerialName("id")
    val id: ClientId,
    @SerialName("name")
    val name: String,
    @SerialName("avatarId")
    val avatarId: UploadId?,
    @SerialName("membership")
    val membership: GroupRosterMembership?,
    @SerialName("hasNextMembership")
    val hasNextMembership: Boolean,
    @SerialName("unpaidSessions")
    val unpaidSessions: Int,
    @SerialName("canRepay")
    val canRepay: Boolean,
    @SerialName("balance")
    val balance: Money,
    @SerialName("attention")
    val attention: GroupClientAttention?,
)
