package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.entityids.CashArticleId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.money.Money

@Serializable
data class CashOperationRequest(
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId,
    @SerialName("articleId")
    val articleId: CashArticleId,
    @SerialName("amount")
    val amount: Money,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("counterpartyEmployeeId")
    val counterpartyEmployeeId: EmployeeId? = null,
    @SerialName("counterpartyText")
    val counterpartyText: String? = null,
    @SerialName("comment")
    val comment: String? = null,
)
