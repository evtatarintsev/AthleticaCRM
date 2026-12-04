package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ClientsDisplaySettings(
    @SerialName("columns")
    val columns: List<String> = listOf("groups", "memberships", "balance"),
    @SerialName("sort")
    val sort: SortStateSchema? = null,
    @SerialName("savedViews")
    val savedViews: List<SavedViewSchema> = emptyList(),
)
