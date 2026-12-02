package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashAccountId

@Serializable
data class ArchiveCashAccountRequest(
    @SerialName("id")
    val id: CashAccountId,
    @SerialName("archived")
    val archived: Boolean,
)
