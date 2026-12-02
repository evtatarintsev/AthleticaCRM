package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DashboardWidgetId

@Serializable
data class DashboardSettings(
    @SerialName("widgets")
    val widgets: List<DashboardWidget> = emptyList(),
    @SerialName("layout")
    val layout: List<DashboardWidgetId> = emptyList(),
)
