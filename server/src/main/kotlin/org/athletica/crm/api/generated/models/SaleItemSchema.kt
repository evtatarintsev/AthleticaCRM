package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.SaleItemId
import org.athletica.crm.core.finance.SaleItemKind
import org.athletica.crm.core.money.Money

@Serializable
data class SaleItemSchema(
    @SerialName("id")
    val id: SaleItemId,
    @SerialName("kind")
    val kind: SaleItemKind,
    @SerialName("name")
    val name: String,
    @SerialName("quantity")
    val quantity: Int,
    @SerialName("unitPrice")
    val unitPrice: Money,
    @SerialName("amount")
    val amount: Money,
)
