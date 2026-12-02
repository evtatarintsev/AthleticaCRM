package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SportCatalogResponse(
    @SerialName("sports")
    val sports: List<SportCatalogSportSchema>,
)
