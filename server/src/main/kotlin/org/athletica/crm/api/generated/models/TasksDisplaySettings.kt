package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class TasksDisplaySettings(
    @SerialName("columns")
    val columns: List<String> = emptyList(),
    @SerialName("sort")
    val sort: SortStateSchema? = null,
    @SerialName("savedViews")
    val savedViews: List<SavedViewSchema> = emptyList(),
)
