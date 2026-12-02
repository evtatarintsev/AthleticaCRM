package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.CashArticleId
import org.athletica.crm.core.finance.CashDirection
import org.athletica.crm.core.money.Money

@Serializable
data class CashFlowRow(
    @SerialName("articleId")
    val articleId: CashArticleId?,
    @SerialName("name")
    val name: String,
    @SerialName("parentId")
    val parentId: CashArticleId?,
    @SerialName("parentName")
    val parentName: String?,
    @SerialName("direction")
    val direction: CashDirection?,
    @SerialName("kind")
    val kind: String,
    @SerialName("amounts")
    val amounts: List<Money>,
    @SerialName("total")
    val total: Money,
)
