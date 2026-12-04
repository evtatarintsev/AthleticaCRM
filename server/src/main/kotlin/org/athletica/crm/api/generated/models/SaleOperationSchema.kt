package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LedgerTransactionId
import org.athletica.crm.core.finance.LedgerKind
import org.athletica.crm.core.money.Money

@Serializable
data class SaleOperationSchema(
    @SerialName("id")
    val id: LedgerTransactionId,
    @SerialName("kind")
    val kind: LedgerKind,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("amount")
    val amount: Money,
    @SerialName("cash")
    val cash: List<SaleCashPartSchema>,
    @SerialName("fromAdvance")
    val fromAdvance: Money,
    @SerialName("performedBy")
    val performedBy: PerformedBy?,
    @SerialName("comment")
    val comment: String?,
    @SerialName("reversed")
    val reversed: Boolean,
    @SerialName("canReverse")
    val canReverse: Boolean,
)
