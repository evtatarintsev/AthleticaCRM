package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.CashAccountId
import org.athletica.crm.core.finance.CashAccountKind
import org.athletica.crm.core.money.Money

@Serializable
data class SaveCashAccountRequest(
    @SerialName("id")
    val id: CashAccountId,
    @SerialName("name")
    val name: String,
    @SerialName("kind")
    val kind: CashAccountKind,
    @SerialName("branchId")
    val branchId: BranchId? = null,
    @SerialName("openingBalance")
    val openingBalance: Money? = null,
    @SerialName("openingOn")
    val openingOn: LocalDate? = null,
)
