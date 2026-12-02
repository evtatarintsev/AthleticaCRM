package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SportCatalogDisciplineSchema(
    @SerialName("key")
    val key: String,
    @SerialName("names")
    val names: SportCatalogNamesSchema,
    @SerialName("aliases")
    val aliases: List<String>,
)
