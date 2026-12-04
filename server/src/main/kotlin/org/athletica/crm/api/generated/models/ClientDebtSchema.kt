package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.money.Money

@Serializable
data class ClientDebtSchema(
    @SerialName("saleId")
    val saleId: SaleId,
    @SerialName("soldOn")
    val soldOn: LocalDate,
    @SerialName("debt")
    val debt: Money,
)
