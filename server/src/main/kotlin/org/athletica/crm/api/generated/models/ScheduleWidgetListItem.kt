package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ScheduleWidgetId

@Serializable
data class ScheduleWidgetListItem(
    @SerialName("id")
    val id: ScheduleWidgetId,
    @SerialName("name")
    val name: String,
    @SerialName("enabled")
    val enabled: Boolean,
)
