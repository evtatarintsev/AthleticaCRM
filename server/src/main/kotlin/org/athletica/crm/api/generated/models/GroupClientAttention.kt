package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class GroupClientAttention {
    @SerialName("DEBT")
    DEBT,
    @SerialName("NO_MEMBERSHIP")
    NO_MEMBERSHIP,
    @SerialName("MEMBERSHIP_ENDING")
    MEMBERSHIP_ENDING,
}
