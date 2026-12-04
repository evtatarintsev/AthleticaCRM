package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class OrgBalanceDetailResponse(
    @SerialName("totalAmount")
    val totalAmount: Money,
    @SerialName("history")
    val history: List<OrgBalanceJournalEntry>,
)
