package org.athletica.crm.api.generated.models

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.SaleId

@Serializable
data class CreateSaleRequest(
    @SerialName("id")
    val id: SaleId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("soldOn")
    val soldOn: LocalDate,
    @SerialName("items")
    val items: List<SaleItemInput>,
    @SerialName("payment")
    val payment: PaymentInput? = null,
)
