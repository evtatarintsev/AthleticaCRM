package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.ScheduleWidgetId

@Serializable
data class ScheduleWidgetIdRequest(
    @SerialName("id")
    val id: ScheduleWidgetId,
)
