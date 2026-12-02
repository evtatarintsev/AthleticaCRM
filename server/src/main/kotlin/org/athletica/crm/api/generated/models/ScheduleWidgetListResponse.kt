package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
data class ScheduleWidgetListResponse(
    @SerialName("widgets")
    val widgets: List<ScheduleWidgetListItem>,
)
