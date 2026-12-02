package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.ScheduleWidgetId
import org.athletica.crm.core.widgets.WidgetHorizon

@Serializable
data class EditScheduleWidgetRequest(
    @SerialName("id")
    val id: ScheduleWidgetId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("enabled")
    val enabled: Boolean,
    @SerialName("horizon")
    val horizon: WidgetHorizon,
    @SerialName("showCoaches")
    val showCoaches: Boolean,
    @SerialName("showHall")
    val showHall: Boolean,
    @SerialName("showDisciplines")
    val showDisciplines: Boolean,
    @SerialName("excludedGroupIds")
    val excludedGroupIds: List<GroupId>,
)
