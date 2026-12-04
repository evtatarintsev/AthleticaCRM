package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashArticleId

@Serializable
data class ArchiveCashArticleRequest(
    @SerialName("id")
    val id: CashArticleId,
    @SerialName("archived")
    val archived: Boolean,
)
