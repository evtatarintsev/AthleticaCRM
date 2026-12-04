package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppInvitationsResponse(
    @SerialName("invitations")
    val invitations: List<ClientAppInvitationSchema>,
)
