package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SportCatalogSportSchema(
    @SerialName("key")
    val key: String,
    @SerialName("names")
    val names: SportCatalogNamesSchema,
    @SerialName("disciplines")
    val disciplines: List<SportCatalogDisciplineSchema>,
)
