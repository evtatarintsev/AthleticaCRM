package org.athletica.crm.api.generated.models

import kotlinx.serialization.*
import org.athletica.crm.core.entityids.DashboardWidgetId

@Serializable
@SerialName("sessions")
data class DashboardWidgetSessions(
    @SerialName("id")
    val id: DashboardWidgetId,
    @SerialName("title")
    val title: String? = null,
) : DashboardWidget
