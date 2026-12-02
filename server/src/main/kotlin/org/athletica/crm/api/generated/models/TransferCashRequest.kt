package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.money.Money

@Serializable
data class TransferCashRequest(
    @SerialName("fromCashAccountId")
    val fromCashAccountId: CashAccountId,
    @SerialName("toCashAccountId")
    val toCashAccountId: CashAccountId,
    @SerialName("amount")
    val amount: Money,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("comment")
    val comment: String? = null,
)
