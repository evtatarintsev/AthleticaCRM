package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class ClientAppMembershipState {
    @SerialName("INACTIVE")
    INACTIVE,
    @SerialName("ACTIVE")
    ACTIVE,
    @SerialName("CLOSED")
    CLOSED,
    @SerialName("REVOKED")
    REVOKED,
}
