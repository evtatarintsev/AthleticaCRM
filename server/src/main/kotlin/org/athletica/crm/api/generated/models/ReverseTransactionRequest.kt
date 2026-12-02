package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.LedgerTransactionId

@Serializable
data class ReverseTransactionRequest(
    @SerialName("transactionId")
    val transactionId: LedgerTransactionId,
    @SerialName("reason")
    val reason: String,
)
