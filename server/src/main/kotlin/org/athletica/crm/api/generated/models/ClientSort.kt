package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientSort(
    @SerialName("field")
    val field: ClientSortField,
    @SerialName("direction")
    val direction: SortDirectionSchema = SortDirectionSchema.Asc,
)
