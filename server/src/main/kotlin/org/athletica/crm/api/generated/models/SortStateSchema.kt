package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class SortStateSchema(
    @SerialName("columnId")
    val columnId: String,
    @SerialName("direction")
    val direction: SortDirectionSchema,
)
