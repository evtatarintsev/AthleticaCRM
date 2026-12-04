package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class CashArticlesResponse(
    @SerialName("articles")
    val articles: List<CashArticleSchema>,
)
