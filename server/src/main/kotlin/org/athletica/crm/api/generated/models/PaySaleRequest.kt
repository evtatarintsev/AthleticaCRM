package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleId

@Serializable
data class PaySaleRequest(
    @SerialName("saleId")
    val saleId: SaleId,
    @SerialName("occurredOn")
    val occurredOn: LocalDate,
    @SerialName("payment")
    val payment: PaymentInput,
    @SerialName("comment")
    val comment: String? = null,
)
