package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleId

@Serializable
data class CancelSaleRequest(
    @SerialName("saleId")
    val saleId: SaleId,
    @SerialName("reason")
    val reason: String,
)
