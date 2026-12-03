package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class HelpArticleResponse(
    @SerialName("id")
    val id: String,
    @SerialName("title")
    val title: String,
    @SerialName("section")
    val section: String,
    @SerialName("markdown")
    val markdown: String,
)
