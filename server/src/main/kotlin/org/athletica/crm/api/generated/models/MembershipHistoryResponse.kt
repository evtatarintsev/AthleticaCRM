package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class MembershipHistoryResponse(
    @SerialName("entries")
    val entries: List<MembershipHistoryEntrySchema>,
)
