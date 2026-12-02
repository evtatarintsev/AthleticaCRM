package org.athletica.crm.api.generated.models

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.SaleId
import org.athletica.crm.core.finance.SalePaymentState
import org.athletica.crm.core.money.Money

@Serializable
data class SaleDetailResponse(
    @SerialName("id")
    val id: SaleId,
    @SerialName("clientId")
    val clientId: ClientId,
    @SerialName("soldOn")
    val soldOn: LocalDate,
    @SerialName("performedBy")
    val performedBy: PerformedBy?,
    @SerialName("items")
    val items: List<SaleItemSchema>,
    @SerialName("total")
    val total: Money,
    @SerialName("paid")
    val paid: Money,
    @SerialName("returned")
    val returned: Money,
    @SerialName("debt")
    val debt: Money,
    @SerialName("paymentState")
    val paymentState: SalePaymentState,
    @SerialName("cancelledAt")
    val cancelledAt: Instant?,
    @SerialName("cancelReason")
    val cancelReason: String?,
    @SerialName("operations")
    val operations: List<SaleOperationSchema>,
)
