package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class CashJournalResponse(
    @SerialName("entries")
    val entries: List<CashJournalEntry>,
    @SerialName("count")
    val count: Int,
    @SerialName("receipts")
    val receipts: Money,
    @SerialName("expenses")
    val expenses: Money,
)
