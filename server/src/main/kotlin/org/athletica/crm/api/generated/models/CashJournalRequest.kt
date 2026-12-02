package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.entityids.CashArticleId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.finance.LedgerKind

@Serializable
data class CashJournalRequest(
    @SerialName("from")
    val from: LocalDate,
    @SerialName("to")
    val to: LocalDate,
    @SerialName("cashAccountIds")
    val cashAccountIds: List<CashAccountId> = emptyList(),
    @SerialName("articleIds")
    val articleIds: List<CashArticleId> = emptyList(),
    @SerialName("kinds")
    val kinds: List<LedgerKind> = emptyList(),
    @SerialName("clientId")
    val clientId: ClientId? = null,
    @SerialName("employeeId")
    val employeeId: EmployeeId? = null,
    @SerialName("includeReversed")
    val includeReversed: Boolean = true,
    @SerialName("limit")
    val limit: Int = 50,
    @SerialName("offset")
    val offset: Int = 0,
)
