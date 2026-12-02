package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LedgerTransactionId
import org.athletica.crm.core.finance.LedgerKind
import org.athletica.crm.core.money.Money

@Serializable
data class ClientAppBalanceEntrySchema(
    @SerialName("id")
    val id: LedgerTransactionId,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("kind")
    val kind: LedgerKind,
    @SerialName("amount")
    val amount: Money,
)
