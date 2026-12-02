package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.entityids.CashArticleId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LedgerTransactionId
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.finance.LedgerKind
import org.athletica.crm.core.money.Money

@Serializable
data class CashJournalEntry(
    @SerialName("id")
    val id: LedgerTransactionId,
    @SerialName("kind")
    val kind: LedgerKind,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("cashAccountId")
    val cashAccountId: CashAccountId,
    @SerialName("cashAccountName")
    val cashAccountName: String,
    @SerialName("articleId")
    val articleId: CashArticleId?,
    @SerialName("articleName")
    val articleName: String?,
    @SerialName("amount")
    val amount: Money,
    @SerialName("clientId")
    val clientId: ClientId?,
    @SerialName("clientName")
    val clientName: String?,
    @SerialName("saleId")
    val saleId: SaleId?,
    @SerialName("counterparty")
    val counterparty: String?,
    @SerialName("comment")
    val comment: String?,
    @SerialName("performedBy")
    val performedBy: PerformedBy?,
    @SerialName("reversed")
    val reversed: Boolean,
    @SerialName("reversalReason")
    val reversalReason: String?,
    @SerialName("reversedBy")
    val reversedBy: PerformedBy?,
    @SerialName("counterCashAccountId")
    val counterCashAccountId: CashAccountId? = null,
    @SerialName("counterCashAccountName")
    val counterCashAccountName: String? = null,
    @SerialName("canReverse")
    val canReverse: Boolean = false,
)
