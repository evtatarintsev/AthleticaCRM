package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.finance.SalePaymentState
import org.athletica.crm.core.money.Money

@Serializable
data class MembershipSaleSchema(
    @SerialName("saleId")
    val saleId: SaleId,
    @SerialName("paid")
    val paid: Money,
    @SerialName("debt")
    val debt: Money,
    @SerialName("paymentState")
    val paymentState: SalePaymentState,
)
