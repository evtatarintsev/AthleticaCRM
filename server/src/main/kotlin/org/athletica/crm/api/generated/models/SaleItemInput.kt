package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.money.Money

@Serializable
data class SaleItemInput(
    @SerialName("name")
    val name: String,
    @SerialName("quantity")
    val quantity: Int,
    @SerialName("unitPrice")
    val unitPrice: Money,
)
