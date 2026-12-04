package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.ScheduleWidgetId
import org.athletica.crm.core.widgets.WidgetHorizon

@Serializable
data class CreateScheduleWidgetRequest(
    @SerialName("id")
    val id: ScheduleWidgetId,
    @SerialName("name")
    val name: NonBlankName,
    @SerialName("enabled")
    val enabled: Boolean = true,
    @SerialName("horizon")
    val horizon: WidgetHorizon = WidgetHorizon.from(30),
    @SerialName("showCoaches")
    val showCoaches: Boolean = false,
    @SerialName("showHall")
    val showHall: Boolean = true,
    @SerialName("showDisciplines")
    val showDisciplines: Boolean = true,
    @SerialName("excludedGroupIds")
    val excludedGroupIds: List<GroupId> = emptyList(),
)
