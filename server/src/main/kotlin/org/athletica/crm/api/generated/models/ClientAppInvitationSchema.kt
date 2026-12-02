package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.OrgId

@Serializable
data class ClientAppInvitationSchema(
    @SerialName("orgId")
    val orgId: OrgId,
    @SerialName("orgName")
    val orgName: String,
    @SerialName("invitedAt")
    val invitedAt: Instant,
    @SerialName("clientCount")
    val clientCount: Int,
)
