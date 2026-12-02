package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class MembershipListResponse(
    @SerialName("memberships")
    val memberships: List<MembershipSchema>,
)
