package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.money.Money

@Serializable
data class PayoutAdvanceRequest(
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId,
    @SerialName("amount")
    val amount: Money,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("comment")
    val comment: String? = null,
)
