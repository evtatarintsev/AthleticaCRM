package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class HelpSectionSchema(
    @SerialName("title")
    val title: String,
    @SerialName("articles")
    val articles: List<HelpArticleLinkSchema>,
)
