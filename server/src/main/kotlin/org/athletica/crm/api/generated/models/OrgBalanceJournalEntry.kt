package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlin.uuid.Uuid
import kotlinx.serialization.*
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.orgbalance.OrgBalanceOperationType

@Serializable
data class OrgBalanceJournalEntry(
    @SerialName("id")
    val id: Uuid,
    @SerialName("amount")
    val amount: Money,
    @SerialName("balanceAfter")
    val balanceAfter: Money,
    @SerialName("operationType")
    val operationType: OrgBalanceOperationType,
    @SerialName("description")
    val description: String,
    @SerialName("createdAt")
    val createdAt: Instant,
)
