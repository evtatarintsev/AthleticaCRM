package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppMembershipsResponse(
    @SerialName("memberships")
    val memberships: List<ClientAppMembershipSchema>,
)
