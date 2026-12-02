package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleId

@Serializable
data class SaleRequest(
    @SerialName("saleId")
    val saleId: SaleId,
)
