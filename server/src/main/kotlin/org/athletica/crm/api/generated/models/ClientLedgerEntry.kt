package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LedgerTransactionId
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.finance.LedgerKind
import org.athletica.crm.core.money.Money

@Serializable
data class ClientLedgerEntry(
    @SerialName("id")
    val id: LedgerTransactionId,
    @SerialName("kind")
    val kind: LedgerKind,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("createdAt")
    val createdAt: Instant,
    @SerialName("amount")
    val amount: Money,
    @SerialName("balanceAfter")
    val balanceAfter: Money,
    @SerialName("fromAdvance")
    val fromAdvance: Money,
    @SerialName("performedBy")
    val performedBy: PerformedBy?,
    @SerialName("comment")
    val comment: String?,
    @SerialName("saleId")
    val saleId: SaleId?,
    @SerialName("reversed")
    val reversed: Boolean,
)
