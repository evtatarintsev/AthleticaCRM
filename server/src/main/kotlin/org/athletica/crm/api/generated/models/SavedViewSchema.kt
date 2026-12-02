package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import kotlinx.serialization.json.JsonElement

@Serializable
data class SavedViewSchema(
    @SerialName("id")
    val id: String,
    @SerialName("name")
    val name: String,
    @SerialName("filterJson")
    val filterJson: JsonElement,
    @SerialName("sort")
    val sort: SortStateSchema? = null,
)
