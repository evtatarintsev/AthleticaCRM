package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientAppProfilesResponse(
    @SerialName("profiles")
    val profiles: List<ClientAppProfileSchema>,
    @SerialName("newInvitations")
    val newInvitations: Int,
)
