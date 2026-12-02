package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashArticleId
import org.athletica.crm.core.finance.CashDirection

@Serializable
data class CashArticleSchema(
    @SerialName("id")
    val id: CashArticleId,
    @SerialName("name")
    val name: String,
    @SerialName("direction")
    val direction: CashDirection,
    @SerialName("parentId")
    val parentId: CashArticleId?,
    @SerialName("isGroup")
    val isGroup: Boolean,
    @SerialName("systemCode")
    val systemCode: String?,
    @SerialName("archived")
    val archived: Boolean,
)
